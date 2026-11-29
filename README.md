# RBz

A lightweight browser in the spirit of Zen (vertical tabs, workspaces, split view, minimal UI), written in Rust.

RBz is a Rust browser shell around an embedded engine. Right now it uses the operating system's WebView through [wry](https://github.com/tauri-apps/wry): WebKitGTK on Linux, WKWebView on macOS and WebView2 on Windows. All engine access goes through the `Engine` trait in `crates/engine`, so a Servo backend can be added later.

## Layout

| Crate | Purpose |
| --- | --- |
| `crates/engine` (`rbz-engine`) | `Engine` trait, wry backend, address-bar input handling |
| `crates/shell` (`rbz`) | The browser window and chrome, built with [iced](https://iced.rs) |

## Download (Windows)

Each CI run builds a ready-to-run `rbz.exe`. Open the repository's **Actions** tab, pick the latest run, and download **rbz-windows-x64** from the Artifacts section. Unzip it and double-click `rbz.exe`. Windows SmartScreen may warn because the exe is unsigned: choose **More info**, then **Run anyway**.

## Build and run

You need Rust 1.92 or newer.

- **Linux (Debian/Ubuntu):** `sudo apt install libwebkit2gtk-4.1-dev libxdo-dev`
- **macOS:** nothing extra.
- **Windows:** the WebView2 runtime, which ships with Windows 10 and 11.

```sh
cargo run --release -p rbz
```

On a Linux Wayland session, RBz runs through XWayland, because wry can only embed a webview into an X11 window there.

## Status

Milestone 1 of the [plan](https://claude.ai/artifact/2Qm1y4MaS89cHiSBUyfDUA) gives you one window and one webview, plus an address bar with back, forward and reload. Text that isn't a URL becomes a DuckDuckGo search.

Next up is milestone 2: a vertical tab sidebar, pinned tabs, and unloading background tabs.
