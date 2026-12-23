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

## Tab sharing

Two RBz browsers can see each other's open tabs: which tab the other person is looking at, whether it's playing sound, and whether their browser is open. Their tabs appear under yours in the sidebar; click one to open it. Sharing is off until you set it up, the "Sharing tabs" button at the bottom of the sidebar pauses it, and right-clicking a tab lets you keep it private.

Click one of their tabs to watch it live: their current tab appears in place of your page, updated a couple of times a second, and their sidebar shows that you're watching. If it's a video (YouTube, Vimeo or a video file), you watch it together instead: it opens for you too and stays in sync, so a play, pause or skip on either side happens for both of you.

The browsers meet on a free Firebase Realtime Database. Everything is encrypted with your pairing code before it is sent, so the database only holds unreadable data. One-time setup:

1. Open https://console.firebase.google.com, choose **Create a project**, name it (for example `rbz`) and turn off Google Analytics.
2. In the project, open **Build → Realtime Database → Create database**, pick a location near you and start in **locked mode**.
3. On the database's **Rules** tab, replace the rules with the block below and press **Publish**.
4. Copy the database address shown at the top of the **Data** tab (like `https://rbz-1234-default-rtdb.europe-west1.firebasedatabase.app`).
5. In RBz, open Settings (gear) → **Tab sharing**: enter your name, paste the address as the relay, press **New** and then **Copy**, and send the code to your partner privately.
6. On your partner's RBz, enter their name, the same relay address and the same pairing code.

```json
{
  "rules": {
    "rbz": {
      "$room": {
        ".read": true,
        "$device": {
          ".write": true,
          ".validate": "newData.isString() && newData.val().length < 200000"
        }
      }
    }
  }
}
```

The room's address is derived from the pairing code, so only someone with the code can find it, and only someone with the code can read what's in it.

## Importing from other browsers

Settings › Data › **Import from another browser** brings over history,
bookmarks, saved passwords and cookies (so you stay signed in) from Chrome,
Edge, Opera, Opera GX, Brave, Vivaldi, Firefox, Zen, LibreWolf, Floorp and
Waterfox. Nothing in the other browser is changed: each database is copied
first. The reading lives in its own crate, `crates/import` (`rbz-import`).

- **Passwords** are saved into WebView2's own password manager, which fills
  them in on sign-in pages. WebView2 keeps that store locked while it runs,
  so they are added the next time RBz starts (there is a Restart button);
  until then they wait in `%APPDATA%\RBz\pending-logins.bin`, encrypted for
  your Windows account.
- **Chrome 127+** locks new passwords and cookies to Chrome itself
  ("app-bound encryption"), so RBz can't read those. Export the passwords
  from Google Password Manager › Settings › Export passwords and use
  *Import passwords from a CSV file*, then delete the CSV. Chrome cookies
  that are locked mean signing in to those sites again. Firefox and Zen have
  no such lock, so their sign-ins come over directly.
- Close Chrome-based browsers completely before importing their cookies:
  they keep the cookie file locked while open.
- A Firefox or Zen primary password is asked for when one is set.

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

RBz now has a Zen-style vertical sidebar with back, forward and reload buttons, an address bar, a **New tab** button and a list of tabs you can switch between or close. Each tab gets its own webview. At most 5 stay loaded, pinned ones included, and older background tabs reload when you select them again (other tabs are unloaded before pinned ones). Links that try to open a new window open in a new tab. On Windows, a pop-up you click for, such as "Sign in with Google", opens in a small window of its own so it can report back to the page. Ctrl+T opens a search bar in the middle of the window, Ctrl+W closes the current tab, Ctrl+L jumps to the address bar and F5 reloads. These shortcuts work even when the page has focus. Ctrl+Tab and Ctrl+Shift+Tab switch tabs, Ctrl+1 to Ctrl+9 jump to a tab, Ctrl+Shift+T reopens the last closed tab, and Ctrl+F finds text on the page.

RBz draws its own title bar, Zen style. Move the mouse to the top edge of the window and a bar slides down over the page (without moving it) with your bookmarks bar, a Bookmarks list and minimize/maximize/close. The ⋯ menu, sidebar toggle and back/forward/reload sit at the top of the sidebar (and on the bar while the sidebar is hidden). Drag its empty space to move the window (double-click to maximize) and drag the window's edges to resize it. Turn off "Hide the toolbar until the mouse reaches the top" in Settings to keep it always visible. The ⋯ menu has new tab, reopen closed tab, bookmarks, history, find, zoom, settings and exit. The star in the address bar bookmarks the page, and the link button copies its address. The clock and gear at the bottom of the sidebar open History and Settings.

Zoom with Ctrl+plus, Ctrl+minus and Ctrl+0, or hold Ctrl and scroll. Each site remembers its zoom, and the level shows at the right of the address bar when it isn't 100% (click it to reset).

The address bar and the Ctrl+T bar work like a normal browser's. They autofill sites you visit often as you type ("you" becomes "youtube.com"), and a dropdown lists matching pages and past Google searches, ranked by how often and how recently you used them. Use the arrow keys and Enter, or click, to pick one.

Tabs work the Zen way. Pinned tabs sit in a grid of site icons at the top of the sidebar and always stay there: hover a loaded one and press **−** to unload it (it dims and frees its memory, and reloads when you click it). Below the divider are your other tabs, each with a **✕** that closes it; **Clear** closes all of them at once. Right-click a tab for Reload, Unload (pinned tabs), Pin/Unpin and Close. Site icons are fetched once and cached.

Starting RBz while it is already open brings the open window forward instead of starting a second one. Your open tabs come back when you restart RBz, and the pages you visit are saved to history. Click **History** in the sidebar (or press Ctrl+H) to search it, reopen a page or clear it. Sign-ins, cookies and site data are kept in one profile folder (`%LOCALAPPDATA%\RBz\Profile` on Windows), so they survive restarts and new downloads of the exe.

On Windows, RBz blocks ads and trackers using the EasyList and EasyPrivacy lists, including ad iframes (and the iframes inside them), which are stopped before they load. The lists are downloaded once and refreshed weekly. Background tabs are also switched to WebView2's low-memory mode. To keep the number of `msedgewebview2.exe` processes down, tabs on the same site share a process, at most 4 page processes run at once, and iframes from other sites run inside their page's process instead of one each. Microsoft SmartScreen warns about phishing and malware sites.

Next in the [plan](https://claude.ai/artifact/2Qm1y4MaS89cHiSBUyfDUA): workspaces and restoring your session.
