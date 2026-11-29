use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use raw_window_handle::HasWindowHandle;
use wry::dpi::{LogicalPosition, LogicalSize};
use wry::{NewWindowResponse, PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder};

use crate::{Bounds, Engine, EngineEvent};

/// Forwards browser shortcuts from the page to the shell, so Ctrl+T and the
/// rest work whether the page or the sidebar has keyboard focus.
const SHORTCUT_SCRIPT: &str = r#"
window.addEventListener('keydown', function (e) {
  if (!(e.ctrlKey || e.metaKey) || e.altKey || e.shiftKey) return;
  var key = (e.key || '').toLowerCase();
  if (['t', 'w', 'l', 'h'].indexOf(key) === -1) return;
  e.preventDefault();
  e.stopPropagation();
  window.ipc.postMessage('rbz-shortcut:' + key);
}, true);
"#;

thread_local! {
    // One shared context for every tab: one profile on disk (cookies,
    // logins, cache, site data) and, on Windows, one set of WebView2
    // processes instead of one per tab.
    static CONTEXT: RefCell<WebContext> = RefCell::new(WebContext::new(profile_dir()));
}

/// The browser profile folder, which must not depend on where the exe is,
/// or every new download would start signed out with no site data.
fn profile_dir() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
    }?;
    let dir = base.join("RBz").join("Profile");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

/// Engine backend built on the operating system's WebView, through wry:
/// WebKitGTK on Linux, WKWebView on macOS and WebView2 on Windows.
pub struct WryEngine {
    view: WebView,
}

impl WryEngine {
    /// Creates a webview as a child of `parent`, placed at `bounds`.
    ///
    /// `on_event` is called on the UI thread whenever the page reports
    /// something, so the shell only wakes up when there is news.
    pub fn new<W: HasWindowHandle>(
        parent: &W,
        url: &str,
        bounds: Bounds,
        on_event: impl Fn(EngineEvent) + 'static,
    ) -> Result<Self, String> {
        let tx = Rc::new(on_event);
        let title_tx = Rc::clone(&tx);
        let window_tx = Rc::clone(&tx);
        let ipc_tx = Rc::clone(&tx);

        let view = CONTEXT
            .with_borrow_mut(|context| {
                WebViewBuilder::new_with_web_context(context)
                    .with_url(url)
                    .with_bounds(to_rect(bounds))
                    .with_focused(false)
                    .with_on_page_load_handler(move |event, url| {
                        let event = match event {
                            PageLoadEvent::Started => EngineEvent::LoadStarted(url),
                            PageLoadEvent::Finished => EngineEvent::LoadFinished(url),
                        };
                        tx(event);
                    })
                    .with_document_title_changed_handler(move |title| {
                        title_tx(EngineEvent::TitleChanged(title));
                    })
                    .with_initialization_script(SHORTCUT_SCRIPT)
                    .with_ipc_handler(move |request| {
                        if let Some(key) = request.body().strip_prefix("rbz-shortcut:") {
                            ipc_tx(EngineEvent::Shortcut(key.to_string()));
                        }
                    })
                    .with_new_window_req_handler(move |url, _features| {
                        window_tx(EngineEvent::NewWindowRequested(url));
                        NewWindowResponse::Deny
                    })
                    .build_as_child(parent)
            })
            .map_err(|e| e.to_string())?;

        #[cfg(windows)]
        if let Err(err) = crate::windows::install_request_filter(&view) {
            eprintln!("rbz: ad blocking unavailable: {err}");
        }

        Ok(Self { view })
    }
}

fn to_rect(b: Bounds) -> Rect {
    Rect {
        position: LogicalPosition::new(b.x, b.y).into(),
        size: LogicalSize::new(b.width.max(1.0), b.height.max(1.0)).into(),
    }
}

impl Engine for WryEngine {
    fn navigate(&self, url: &str) {
        let _ = self.view.load_url(url);
    }

    fn back(&self) {
        let _ = self.view.go_back();
    }

    fn forward(&self) {
        let _ = self.view.go_forward();
    }

    fn reload(&self) {
        let _ = self.view.reload();
    }

    fn focus(&self) {
        let _ = self.view.focus();
    }

    fn focus_parent(&self) {
        let _ = self.view.focus_parent();
    }

    fn set_visible(&self, visible: bool) {
        let _ = self.view.set_visible(visible);
        #[cfg(windows)]
        crate::windows::set_background(&self.view, !visible);
    }

    fn set_bounds(&self, bounds: Bounds) {
        let _ = self.view.set_bounds(to_rect(bounds));
    }

    fn current_url(&self) -> Option<String> {
        self.view.url().ok()
    }
}
