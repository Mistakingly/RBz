//! RBz: a lightweight, Zen-style browser shell written in Rust.
//!
//! Milestone 1: one window, one webview, an address bar and
//! back / forward / reload. The page itself is rendered by the engine
//! (see `rbz-engine`); this crate only draws the browser chrome.

// Release builds on Windows open without a console window.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::cell::RefCell;
use std::time::Duration;

use iced::widget::{button, column, container, row, text, text_input};
use iced::window::{self, Window};
use iced::{Element, Length, Size, Subscription, Task};
use raw_window_handle::{HandleError, HasWindowHandle, WindowHandle};
use rbz_engine::{Bounds, Engine, EngineEvent, WryEngine, normalize_input};

const HOME_URL: &str = "https://duckduckgo.com";
const TOOLBAR_HEIGHT: f32 = 44.0;
const INITIAL_SIZE: Size = Size::new(1200.0, 800.0);

thread_local! {
    // Webviews are not `Send`, so they live on the main (UI) thread, which is
    // where iced runs both `update` and `window::run` callbacks.
    static ENGINE: RefCell<Option<WryEngine>> = const { RefCell::new(None) };
}

fn with_engine(f: impl FnOnce(&WryEngine)) {
    ENGINE.with_borrow(|engine| {
        if let Some(engine) = engine {
            f(engine);
        }
    });
}

fn main() -> iced::Result {
    prefer_x11();
    if let Err(err) = rbz_engine::init_platform() {
        eprintln!("rbz: could not initialise the platform toolkit: {err}");
        std::process::exit(1);
    }

    iced::application(Browser::new, Browser::update, Browser::view)
        .title(Browser::title)
        .subscription(Browser::subscription)
        .window_size(INITIAL_SIZE)
        .run()
}

/// wry can only embed a child webview into an X11 window on Linux, so run
/// through XWayland when a Wayland session is detected.
fn prefer_x11() {
    #[cfg(target_os = "linux")]
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        // SAFETY: called at the very start of `main`, before any other thread exists.
        unsafe {
            std::env::remove_var("WAYLAND_DISPLAY");
            std::env::set_var("GDK_BACKEND", "x11");
        }
    }
}

#[derive(Debug, Default)]
struct Browser {
    window: Option<window::Id>,
    size: Size,
    address: String,
    title: String,
    loading: bool,
    error: Option<String>,
}

#[derive(Debug, Clone)]
enum Message {
    WindowReady(Option<window::Id>),
    EngineCreated(Result<(), String>),
    Resized(window::Id, Size),
    AddressChanged(String),
    Go,
    Back,
    Forward,
    Reload,
    Tick,
}

impl Browser {
    fn new() -> (Self, Task<Message>) {
        let browser = Self {
            size: INITIAL_SIZE,
            address: HOME_URL.to_string(),
            ..Self::default()
        };
        (browser, window::oldest().map(Message::WindowReady))
    }

    fn title(&self) -> String {
        if self.title.is_empty() {
            "RBz".to_string()
        } else {
            format!("{} - RBz", self.title)
        }
    }

    fn page_bounds(&self) -> Bounds {
        Bounds {
            x: 0.0,
            y: f64::from(TOOLBAR_HEIGHT),
            width: f64::from(self.size.width),
            height: f64::from((self.size.height - TOOLBAR_HEIGHT).max(1.0)),
        }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::WindowReady(None) => {
                self.error = Some("no window to attach the webview to".into());
            }
            Message::WindowReady(Some(id)) => {
                self.window = Some(id);
                let url = self.address.clone();
                let bounds = self.page_bounds();
                return window::run(id, move |window| {
                    let engine = WryEngine::new(&Parent(window), &url, bounds)?;
                    ENGINE.set(Some(engine));
                    Ok(())
                })
                .map(Message::EngineCreated);
            }
            Message::EngineCreated(result) => self.error = result.err(),
            Message::Resized(id, size) => {
                if Some(id) == self.window {
                    self.size = size;
                    let bounds = self.page_bounds();
                    with_engine(|e| e.set_bounds(bounds));
                }
            }
            Message::AddressChanged(value) => self.address = value,
            Message::Go => {
                let url = normalize_input(&self.address);
                self.address = url.clone();
                with_engine(|e| e.navigate(&url));
            }
            Message::Back => with_engine(|e| e.back()),
            Message::Forward => with_engine(|e| e.forward()),
            Message::Reload => with_engine(|e| e.reload()),
            Message::Tick => {
                rbz_engine::pump_platform();
                let mut events = Vec::new();
                with_engine(|e| events = e.poll_events());
                for event in events {
                    self.apply(event);
                }
            }
        }
        Task::none()
    }

    fn apply(&mut self, event: EngineEvent) {
        match event {
            EngineEvent::LoadStarted(url) => {
                self.loading = true;
                self.address = url;
            }
            EngineEvent::LoadFinished(url) => {
                self.loading = false;
                self.address = url;
            }
            EngineEvent::TitleChanged(title) => self.title = title,
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let toolbar = row![
            button("<").on_press(Message::Back),
            button(">").on_press(Message::Forward),
            button(if self.loading { "x" } else { "R" }).on_press(Message::Reload),
            text_input("Search or enter address", &self.address)
                .on_input(Message::AddressChanged)
                .on_submit(Message::Go)
                .width(Length::Fill),
        ]
        .spacing(6)
        .padding(6)
        .height(TOOLBAR_HEIGHT);

        // The webview is a native surface drawn on top of this area.
        let page: Element<'_, Message> = match &self.error {
            Some(err) => text(format!("Engine error: {err}")).into(),
            None => text("").into(),
        };

        column![
            toolbar,
            container(page).width(Length::Fill).height(Length::Fill)
        ]
        .into()
    }

    fn subscription(&self) -> Subscription<Message> {
        // Linux needs the GTK loop pumped for WebKitGTK; elsewhere a slower
        // poll is enough to pick up title and URL changes.
        let tick = if rbz_engine::NEEDS_PUMP { 16 } else { 100 };
        Subscription::batch([
            window::resize_events().map(|(id, size)| Message::Resized(id, size)),
            iced::time::every(Duration::from_millis(tick)).map(|_| Message::Tick),
        ])
    }
}

/// Adapts iced's window reference to the sized handle type wry expects.
struct Parent<'a>(&'a dyn Window);

impl HasWindowHandle for Parent<'_> {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        self.0.window_handle()
    }
}
