//! RBz: a lightweight, Zen-style browser shell written in Rust.
//!
//! The window is a vertical sidebar (navigation, address bar, tabs) next to
//! the page. Pages are rendered by the engine (see `rbz-engine`), one webview
//! per tab; this crate only draws the browser chrome.

// Release builds on Windows open without a console window.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use iced::futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use iced::futures::{Stream, StreamExt};
use iced::keyboard::{self, key};
use iced::widget::text::Wrapping;
use iced::widget::{button, column, container, row, scrollable, text, text_input};
use iced::window::{self, Window};
use iced::{
    Background, Border, Color, Element, Event, Length, Size, Subscription, Task, Theme, mouse,
};
use raw_window_handle::{HandleError, HasWindowHandle, WindowHandle};
use rbz_engine::{Bounds, Engine, EngineEvent, WryEngine, normalize_input};

const HOME_URL: &str = "https://www.google.com";
const SIDEBAR_WIDTH: f32 = 260.0;
/// Gap around the page, so it sits on the sidebar background like a card.
const PAGE_MARGIN: f32 = 8.0;
const INITIAL_SIZE: Size = Size::new(1280.0, 800.0);
/// Webviews kept alive at once. Older background tabs are unloaded and
/// reload from their URL when selected again.
const MAX_LIVE_TABS: usize = 5;
const ADDRESS_ID: &str = "address";

type TabId = u64;

thread_local! {
    // Webviews are not `Send`, so they live on the main (UI) thread, which is
    // where iced runs both `update` and `window::run` callbacks.
    static ENGINES: RefCell<HashMap<TabId, WryEngine>> = RefCell::new(HashMap::new());
}

fn with_engine(id: TabId, f: impl FnOnce(&WryEngine)) {
    ENGINES.with_borrow(|engines| {
        if let Some(engine) = engines.get(&id) {
            f(engine);
        }
    });
}

/// Engine events travel from webview callbacks to the iced runtime through
/// this channel, so the UI only updates (and redraws) when something happens.
struct EventChannel {
    tx: UnboundedSender<(TabId, EngineEvent)>,
    rx: Mutex<Option<UnboundedReceiver<(TabId, EngineEvent)>>>,
}

fn event_channel() -> &'static EventChannel {
    static CHANNEL: OnceLock<EventChannel> = OnceLock::new();
    CHANNEL.get_or_init(|| {
        let (tx, rx) = unbounded();
        EventChannel {
            tx,
            rx: Mutex::new(Some(rx)),
        }
    })
}

fn engine_events() -> impl Stream<Item = Message> {
    let rx = event_channel().rx.lock().ok().and_then(|mut rx| rx.take());
    iced::futures::stream::iter(rx)
        .flatten()
        .map(|(id, event)| Message::Engine(id, event))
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
        .theme(Theme::Dark)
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

#[derive(Debug)]
struct Tab {
    id: TabId,
    title: String,
    url: String,
    loading: bool,
    /// When the tab was last selected, for unloading the oldest ones.
    last_active: u64,
}

impl Tab {
    fn label(&self) -> &str {
        if !self.title.is_empty() {
            &self.title
        } else if self.url.is_empty() || self.url == "about:blank" {
            "New tab"
        } else {
            &self.url
        }
    }
}

#[derive(Debug, Default)]
struct Browser {
    window: Option<window::Id>,
    size: Size,
    tabs: Vec<Tab>,
    active: TabId,
    next_id: TabId,
    clock: u64,
    address: String,
    error: Option<String>,
}

#[derive(Debug, Clone)]
enum Message {
    WindowReady(Option<window::Id>),
    WebviewCreated(TabId, Result<(), String>),
    Resized(window::Id, Size),
    AddressChanged(String),
    Go,
    Back,
    Forward,
    Reload,
    NewTab,
    SelectTab(TabId),
    CloseTab(TabId),
    CloseActiveTab,
    FocusAddress,
    ChromeClicked,
    Engine(TabId, EngineEvent),
    PumpPlatform,
}

impl Browser {
    fn new() -> (Self, Task<Message>) {
        let mut browser = Self {
            size: INITIAL_SIZE,
            ..Self::default()
        };
        browser.add_tab(HOME_URL.to_string());
        (browser, window::oldest().map(Message::WindowReady))
    }

    fn title(&self) -> String {
        match self.active_tab() {
            Some(tab) if !tab.title.is_empty() => format!("{} - RBz", tab.title),
            _ => "RBz".to_string(),
        }
    }

    fn active_tab(&self) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.id == self.active)
    }

    fn tab_mut(&mut self, id: TabId) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    fn page_bounds(&self) -> Bounds {
        Bounds {
            x: f64::from(SIDEBAR_WIDTH),
            y: f64::from(PAGE_MARGIN),
            width: f64::from((self.size.width - SIDEBAR_WIDTH - PAGE_MARGIN).max(1.0)),
            height: f64::from((self.size.height - 2.0 * PAGE_MARGIN).max(1.0)),
        }
    }

    /// Adds a tab without loading it; returns its id.
    fn add_tab(&mut self, url: String) -> TabId {
        let id = self.next_id;
        self.next_id += 1;
        self.tabs.push(Tab {
            id,
            title: String::new(),
            url,
            loading: false,
            last_active: 0,
        });
        id
    }

    fn open_tab(&mut self, url: String) -> Task<Message> {
        let id = self.add_tab(url);
        self.activate(id)
    }

    /// Shows the given tab, creating its webview if it has none.
    fn activate(&mut self, id: TabId) -> Task<Message> {
        self.clock += 1;
        let clock = self.clock;
        let Some(tab) = self.tab_mut(id) else {
            return Task::none();
        };
        tab.last_active = clock;
        let url = tab.url.clone();
        self.active = id;
        self.address = url.clone();

        let bounds = self.page_bounds();
        let live = ENGINES.with_borrow(|engines| {
            for (other, engine) in engines {
                engine.set_visible(*other == id);
            }
            if let Some(engine) = engines.get(&id) {
                engine.set_bounds(bounds);
                true
            } else {
                false
            }
        });
        if live {
            return Task::none();
        }

        let Some(window) = self.window else {
            return Task::none(); // created once the window is ready
        };
        window::run(window, move |window| {
            let tx = event_channel().tx.clone();
            let engine = WryEngine::new(&Parent(window), &url, bounds, move |event| {
                let _ = tx.unbounded_send((id, event));
            })?;
            ENGINES.with_borrow_mut(|engines| engines.insert(id, engine));
            Ok(())
        })
        .map(move |result| Message::WebviewCreated(id, result))
    }

    /// Drops the webviews of the least recently used background tabs.
    fn unload_old_tabs(&mut self) {
        ENGINES.with_borrow_mut(|engines| {
            while engines.len() > MAX_LIVE_TABS {
                let oldest = self
                    .tabs
                    .iter()
                    .filter(|t| t.id != self.active && engines.contains_key(&t.id))
                    .min_by_key(|t| t.last_active)
                    .map(|t| t.id);
                match oldest {
                    Some(id) => {
                        engines.remove(&id);
                    }
                    None => break,
                }
            }
        });
    }

    fn close_tab(&mut self, id: TabId) -> Task<Message> {
        let Some(index) = self.tabs.iter().position(|t| t.id == id) else {
            return Task::none();
        };
        self.tabs.remove(index);
        ENGINES.with_borrow_mut(|engines| engines.remove(&id));

        if self.tabs.is_empty() {
            return self.open_tab(HOME_URL.to_string());
        }
        if id == self.active {
            let next = self.tabs[index.min(self.tabs.len() - 1)].id;
            return self.activate(next);
        }
        Task::none()
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::WindowReady(None) => {
                self.error = Some("no window to attach the webview to".into());
            }
            Message::WindowReady(Some(id)) => {
                self.window = Some(id);
                return self.activate(self.active);
            }
            Message::WebviewCreated(id, result) => match result {
                Ok(()) => {
                    if !self.tabs.iter().any(|t| t.id == id) {
                        // Closed while its webview was being created.
                        ENGINES.with_borrow_mut(|engines| engines.remove(&id));
                    } else if id != self.active {
                        with_engine(id, |e| e.set_visible(false));
                    } else {
                        // Re-apply bounds: some platforms ignore the initial ones
                        // for the second and later child webviews.
                        let bounds = self.page_bounds();
                        with_engine(id, |e| e.set_bounds(bounds));
                    }
                    self.unload_old_tabs();
                    self.error = None;
                }
                Err(err) => {
                    eprintln!("rbz: webview failed: {err}");
                    self.error = Some(err);
                }
            },
            Message::Resized(id, size) => {
                if Some(id) == self.window {
                    self.size = size;
                    let bounds = self.page_bounds();
                    with_engine(self.active, |e| e.set_bounds(bounds));
                }
            }
            Message::AddressChanged(value) => self.address = value,
            Message::Go => {
                let url = normalize_input(&self.address);
                self.address = url.clone();
                if let Some(tab) = self.tab_mut(self.active) {
                    tab.url = url.clone();
                }
                let live = ENGINES.with_borrow(|e| e.contains_key(&self.active));
                if !live {
                    return self.activate(self.active);
                }
                with_engine(self.active, |e| {
                    e.navigate(&url);
                    e.focus();
                });
            }
            Message::Back => with_engine(self.active, |e| e.back()),
            Message::Forward => with_engine(self.active, |e| e.forward()),
            Message::Reload => with_engine(self.active, |e| e.reload()),
            Message::NewTab => {
                let task = self.open_tab("about:blank".to_string());
                self.address.clear();
                return task.chain(iced::widget::operation::focus(ADDRESS_ID));
            }
            Message::SelectTab(id) => return self.activate(id),
            Message::CloseTab(id) => return self.close_tab(id),
            Message::CloseActiveTab => return self.close_tab(self.active),
            Message::FocusAddress => {
                with_engine(self.active, |e| e.focus_parent());
                return iced::widget::operation::focus(ADDRESS_ID);
            }
            // A click on the chrome must pull keyboard focus back from the
            // page; otherwise typing keeps going to the webview (Windows).
            Message::ChromeClicked => with_engine(self.active, |e| e.focus_parent()),
            Message::Engine(id, event) => return self.apply(id, event),
            Message::PumpPlatform => rbz_engine::pump_platform(),
        }
        Task::none()
    }

    fn apply(&mut self, id: TabId, event: EngineEvent) -> Task<Message> {
        let active = id == self.active;
        let loading = matches!(event, EngineEvent::LoadStarted(_));
        let Some(tab) = self.tab_mut(id) else {
            return Task::none();
        };
        match event {
            EngineEvent::LoadStarted(url) | EngineEvent::LoadFinished(url) => {
                tab.loading = loading;
                tab.url = url.clone();
                // A blank new tab keeps an empty address bar to type into.
                if active && url != "about:blank" {
                    self.address = url;
                }
            }
            EngineEvent::TitleChanged(title) => tab.title = title,
            EngineEvent::NewWindowRequested(url) => return self.open_tab(url),
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let loading = self.active_tab().is_some_and(|t| t.loading);
        let nav = row![
            icon_button("\u{2190}", Message::Back),
            icon_button("\u{2192}", Message::Forward),
            icon_button(
                if loading { "\u{2715}" } else { "\u{21BB}" },
                Message::Reload
            ),
        ]
        .spacing(2);

        let address = text_input("Search Google or type a URL", &self.address)
            .id(ADDRESS_ID)
            .on_input(Message::AddressChanged)
            .on_submit(Message::Go)
            .padding([7, 10])
            .size(13)
            .style(address_style);

        let new_tab = button(text("+  New tab").size(13))
            .width(Length::Fill)
            .padding([7, 10])
            .on_press(Message::NewTab)
            .style(|_, status| tab_style(false, status));

        let tabs = column(self.tabs.iter().map(|tab| self.tab_row(tab))).spacing(2);

        let mut sidebar = column![nav, address, new_tab, scrollable(tabs).height(Length::Fill)]
            .spacing(8)
            .padding([PAGE_MARGIN, 8.0])
            .width(SIDEBAR_WIDTH);
        if let Some(err) = &self.error {
            sidebar = sidebar.push(text(format!("Engine error: {err}")).size(12));
        }

        // The webview is a native surface placed over the empty area on the right.
        container(row![sidebar, container(text("")).width(Length::Fill)])
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::background(SIDEBAR_BG))
            .into()
    }

    fn tab_row<'a>(&self, tab: &'a Tab) -> Element<'a, Message> {
        let active = tab.id == self.active;
        let label = text(tab.label())
            .size(13)
            .wrapping(Wrapping::None)
            .width(Length::Fill);
        let close = button(text("\u{2715}").size(11).center())
            .width(22)
            .height(22)
            .padding(0)
            .on_press(Message::CloseTab(tab.id))
            .style(|_, status| flat_style(status));

        button(
            row![container(label).clip(true).width(Length::Fill), close]
                .spacing(4)
                .align_y(iced::Alignment::Center),
        )
        .width(Length::Fill)
        .padding([5, 10])
        .on_press(Message::SelectTab(tab.id))
        .style(move |_, status| tab_style(active, status))
        .into()
    }

    fn subscription(&self) -> Subscription<Message> {
        // Only Linux needs a timer, to drive the GTK loop WebKitGTK runs on.
        // On Windows and macOS the app sleeps until the user or the page does
        // something, so an idle window uses no CPU.
        let pump = if rbz_engine::NEEDS_PUMP {
            iced::time::every(Duration::from_millis(16)).map(|_| Message::PumpPlatform)
        } else {
            Subscription::none()
        };
        Subscription::batch([
            window::resize_events().map(|(id, size)| Message::Resized(id, size)),
            Subscription::run(engine_events),
            iced::event::listen_with(|event, _status, _window| match event {
                Event::Mouse(mouse::Event::ButtonPressed(_)) => Some(Message::ChromeClicked),
                Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. })
                    if modifiers.command() =>
                {
                    shortcut(&key)
                }
                _ => None,
            }),
            pump,
        ])
    }
}

/// Keyboard shortcuts, active while the browser chrome has focus.
fn shortcut(key: &keyboard::Key) -> Option<Message> {
    match key.as_ref() {
        keyboard::Key::Character("t") => Some(Message::NewTab),
        keyboard::Key::Character("w") => Some(Message::CloseActiveTab),
        keyboard::Key::Character("l") => Some(Message::FocusAddress),
        keyboard::Key::Named(key::Named::F5) => Some(Message::Reload),
        _ => None,
    }
}

const SIDEBAR_BG: Color = Color::from_rgb(0.11, 0.11, 0.13);
const FIELD_BG: Color = Color::from_rgb(0.18, 0.18, 0.21);
const HOVER_BG: Color = Color::from_rgb(0.16, 0.16, 0.19);
const ACTIVE_BG: Color = Color::from_rgb(0.23, 0.23, 0.27);
const TEXT: Color = Color::from_rgb(0.88, 0.88, 0.92);
const ACCENT: Color = Color::from_rgb(0.55, 0.45, 0.95);

fn icon_button(label: &str, message: Message) -> Element<'_, Message> {
    button(text(label).size(16).center())
        .width(34)
        .height(32)
        .on_press(message)
        .style(|_, status| flat_style(status))
        .into()
}

fn flat_style(status: button::Status) -> button::Style {
    let hover = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: hover.then_some(Background::Color(FIELD_BG)),
        text_color: TEXT,
        border: Border::default().rounded(8),
        ..button::Style::default()
    }
}

fn tab_style(active: bool, status: button::Status) -> button::Style {
    let background = if active {
        Some(ACTIVE_BG)
    } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
        Some(HOVER_BG)
    } else {
        None
    };
    button::Style {
        background: background.map(Background::Color),
        text_color: TEXT,
        border: Border::default().rounded(8),
        ..button::Style::default()
    }
}

fn address_style(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let focused = matches!(status, text_input::Status::Focused { .. });
    text_input::Style {
        background: Background::Color(FIELD_BG),
        border: Border {
            radius: 8.0.into(),
            width: 1.0,
            color: if focused { ACCENT } else { FIELD_BG },
        },
        value: TEXT,
        placeholder: Color::from_rgb(0.5, 0.5, 0.55),
        ..text_input::default(theme, status)
    }
}

/// Adapts iced's window reference to the sized handle type wry expects.
struct Parent<'a>(&'a dyn Window);

impl HasWindowHandle for Parent<'_> {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        self.0.window_handle()
    }
}
