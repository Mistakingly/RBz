//! Engine abstraction for RBz.
//!
//! The browser shell talks to web content only through the [`Engine`] trait, so
//! the system WebView backend (wry) can later be joined by a Servo backend
//! without touching the UI code.

pub mod blocker;
mod url;
#[cfg(windows)]
mod windows;
mod wry_backend;

pub use url::normalize_input;
pub use wry_backend::WryEngine;

/// Position and size of a webview inside its parent window, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Something the engine reports back to the shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineEvent {
    LoadStarted(String),
    LoadFinished(String),
    TitleChanged(String),
    /// The page asked to open a link in a new window (for example `target="_blank"`).
    NewWindowRequested(String),
    /// A browser shortcut (Ctrl/Cmd + key) pressed while the page had focus.
    Shortcut(String),
}

/// What the shell can ask any engine backend to do.
pub trait Engine {
    fn navigate(&self, url: &str);
    fn back(&self);
    fn forward(&self);
    fn reload(&self);
    /// Gives keyboard focus to the page.
    fn focus(&self);
    /// Takes keyboard focus away from the page, back to the browser chrome.
    fn focus_parent(&self);
    fn set_bounds(&self, bounds: Bounds);
    /// Shows or hides the page. Hidden pages are told they are in the
    /// background so the engine can reduce their memory use.
    fn set_visible(&self, visible: bool);
    fn current_url(&self) -> Option<String>;
}

/// Prepares the platform toolkit the engine needs. Call once on the main
/// thread before creating any engine.
pub fn init_platform() -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        gtk::init().map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Processes pending platform toolkit events without blocking.
///
/// On Linux, WebKitGTK runs on the GTK main loop, which the iced/winit event
/// loop does not drive, so the shell calls this regularly. On other platforms
/// the webview shares the OS event loop and this does nothing.
pub fn pump_platform() {
    #[cfg(target_os = "linux")]
    {
        while gtk::events_pending() {
            gtk::main_iteration_do(false);
        }
    }
}

/// Whether [`pump_platform`] has work to do on this platform.
pub const NEEDS_PUMP: bool = cfg!(target_os = "linux");
