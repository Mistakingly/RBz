use std::sync::mpsc::{Receiver, Sender, channel};

use raw_window_handle::HasWindowHandle;
use wry::dpi::{LogicalPosition, LogicalSize};
use wry::{PageLoadEvent, Rect, WebView, WebViewBuilder};

use crate::{Bounds, Engine, EngineEvent};

/// Engine backend built on the operating system's WebView, through wry:
/// WebKitGTK on Linux, WKWebView on macOS and WebView2 on Windows.
pub struct WryEngine {
    view: WebView,
    events: Receiver<EngineEvent>,
}

impl WryEngine {
    /// Creates a webview as a child of `parent`, placed at `bounds`.
    pub fn new<W: HasWindowHandle>(parent: &W, url: &str, bounds: Bounds) -> Result<Self, String> {
        let (tx, events) = channel();
        let title_tx: Sender<EngineEvent> = tx.clone();

        let view = WebViewBuilder::new()
            .with_url(url)
            .with_bounds(to_rect(bounds))
            .with_focused(false)
            .with_on_page_load_handler(move |event, url| {
                let event = match event {
                    PageLoadEvent::Started => EngineEvent::LoadStarted(url),
                    PageLoadEvent::Finished => EngineEvent::LoadFinished(url),
                };
                let _ = tx.send(event);
            })
            .with_document_title_changed_handler(move |title| {
                let _ = title_tx.send(EngineEvent::TitleChanged(title));
            })
            .build_as_child(parent)
            .map_err(|e| e.to_string())?;

        Ok(Self { view, events })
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

    fn set_bounds(&self, bounds: Bounds) {
        let _ = self.view.set_bounds(to_rect(bounds));
    }

    fn current_url(&self) -> Option<String> {
        self.view.url().ok()
    }

    fn poll_events(&self) -> Vec<EngineEvent> {
        self.events.try_iter().collect()
    }
}
