//! Small line icons for the browser chrome, drawn as SVG so they look the
//! same on every system (font symbols vary a lot between machines).

use iced::widget::svg;

fn icon(body: &str) -> svg::Handle {
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="white" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{body}</svg>"#
    );
    svg::Handle::from_memory(svg.into_bytes())
}

pub const BACK: &str = r#"<path d="M19 12H5M12 19l-7-7 7-7"/>"#;

pub const FORWARD: &str = r#"<path d="M5 12h14M12 5l7 7-7 7"/>"#;

pub const RELOAD: &str = r#"<path d="M20.5 12a8.5 8.5 0 1 1-2.5-6"/><path d="M20 3v5h-5"/>"#;

pub const CLOSE: &str = r#"<path d="M17 7 7 17M7 7l10 10"/>"#;

pub const MINIMIZE: &str = r#"<path d="M6 12h12"/>"#;

pub const MAXIMIZE: &str = r#"<rect x="6" y="6" width="12" height="12" rx="1.5"/>"#;

pub fn link() -> svg::Handle {
    icon(
        r#"<path d="M10 13a5 5 0 0 0 7.07 0l3-3a5 5 0 0 0-7.07-7.07l-1.5 1.5"/><path d="M14 11a5 5 0 0 0-7.07 0l-3 3a5 5 0 0 0 7.07 7.07l1.5-1.5"/>"#,
    )
}

pub fn check() -> svg::Handle {
    icon(r#"<path d="M20 6 9 17l-5-5"/>"#)
}

pub fn history() -> svg::Handle {
    icon(r#"<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>"#)
}

pub fn settings() -> svg::Handle {
    icon(
        r#"<circle cx="12" cy="12" r="6.5"/><circle cx="12" cy="12" r="2.5"/><path stroke-width="2.6" d="M12 2.5v3M12 18.5v3M2.5 12h3M18.5 12h3M5.3 5.3l2.1 2.1M16.6 16.6l2.1 2.1M5.3 18.7l2.1-2.1M16.6 7.4l2.1-2.1"/>"#,
    )
}

pub const DOTS: &str = r#"<circle cx="5" cy="12" r="1.3" fill="white"/><circle cx="12" cy="12" r="1.3" fill="white"/><circle cx="19" cy="12" r="1.3" fill="white"/>"#;

pub const SIDEBAR: &str =
    r#"<rect x="3.5" y="5" width="17" height="14" rx="2"/><path d="M9.5 5v14"/>"#;

pub fn star(filled: bool) -> svg::Handle {
    let fill = if filled { "white" } else { "none" };
    icon(&format!(
        r#"<path fill="{fill}" d="M12 3.5l2.6 5.3 5.9.9-4.3 4.1 1 5.8L12 16.9l-5.2 2.7 1-5.8-4.3-4.1 5.9-.9z"/>"#
    ))
}

pub const FOLDER: &str = r#"<path d="M3.5 7.5a2 2 0 0 1 2-2h4l2 2h7a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z"/>"#;

pub fn back() -> svg::Handle {
    icon(BACK)
}

pub fn forward() -> svg::Handle {
    icon(FORWARD)
}

pub fn reload() -> svg::Handle {
    icon(RELOAD)
}

pub fn close() -> svg::Handle {
    icon(CLOSE)
}

pub fn dots() -> svg::Handle {
    icon(DOTS)
}

pub fn sidebar() -> svg::Handle {
    icon(SIDEBAR)
}
