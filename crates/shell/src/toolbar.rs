//! The top toolbar (⋯ menu, sidebar toggle, navigation, bookmarks bar and
//! window buttons). It is a small webview of its own, so it can slide down
//! over the page instead of pushing the page down: the shell's own widgets
//! are always drawn underneath the page webviews.

use crate::icons;
use rbz_engine::js_string;

/// Toolbar background, the same colour as the sidebar.
pub const BACKGROUND: (u8, u8, u8) = (28, 28, 33);

/// What the toolbar shows that changes while the browser runs.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct State {
    pub loading: bool,
    /// Whether to show the menu and navigation buttons, which are in the
    /// sidebar while it is shown.
    pub nav: bool,
    pub menu_open: bool,
    pub list_open: bool,
    /// (url, label, site) of each bookmark.
    pub bookmarks: Vec<(String, String, String)>,
}

impl State {
    /// A script that shows this state in the toolbar.
    pub fn script(&self) -> String {
        let marks: Vec<String> = self
            .bookmarks
            .iter()
            .map(|(url, label, site)| {
                format!(
                    "[{},{},{}]",
                    js_string(url),
                    js_string(label),
                    js_string(site)
                )
            })
            .collect();
        format!(
            "window.rbzUpdate&&window.rbzUpdate({{loading:{},nav:{},menu:{},list:{},marks:[{}]}})",
            self.loading,
            self.nav,
            self.menu_open,
            self.list_open,
            marks.join(",")
        )
    }
}

fn svg(body: &str) -> String {
    format!(
        r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{}</svg>"#,
        body.replace("fill=\"white\"", "fill=\"currentColor\"")
    )
}

/// The toolbar page.
pub fn html() -> String {
    TEMPLATE
        .replace("{DOTS}", &svg(icons::DOTS))
        .replace("{SIDEBAR}", &svg(icons::SIDEBAR))
        .replace("{BACK}", &svg(icons::BACK))
        .replace("{FORWARD}", &svg(icons::FORWARD))
        .replace("{RELOAD}", &svg(icons::RELOAD))
        .replace("{STOP}", &svg(icons::CLOSE))
        .replace("{FOLDER}", &svg(icons::FOLDER))
        .replace("{MIN}", &svg(icons::MINIMIZE))
        .replace("{MAX}", &svg(icons::MAXIMIZE))
        .replace("{CLOSE}", &svg(icons::CLOSE))
}

const TEMPLATE: &str = r#"<!doctype html>
<html><head><meta charset="utf-8"><style>
html, body { margin: 0; height: 100%; overflow: hidden; background: #1c1c21;
  color: #e0e0eb; font: 12px "Segoe UI", system-ui, sans-serif;
  user-select: none; -webkit-user-select: none; cursor: default; }
#nav { display: flex; align-items: center; gap: 2px; flex: none; }
#nav[hidden] { display: none; }
#bar { position: fixed; left: 0; right: 0; bottom: 0; height: 40px;
  display: flex; align-items: center; padding-left: 6px; gap: 2px; }
button { border: 0; background: transparent; color: inherit; font: inherit;
  border-radius: 6px; padding: 0; display: flex; align-items: center;
  justify-content: center; outline: none; flex: none; }
button svg { width: 16px; height: 16px; }
.i { width: 30px; height: 28px; }
button:hover { background: #292930; }
button.on, button:active { background: #3b3b45; }
.gap { width: 8px; flex: none; }
#marks { display: flex; gap: 2px; overflow: hidden; min-width: 0; flex: 0 1 auto; }
.m { height: 28px; padding: 0 8px; gap: 6px; max-width: 170px; }
.m span { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.m img, .m i { width: 14px; height: 14px; flex: none; border-radius: 3px; }
.m i { background: #2e2e36; font: 9px/14px sans-serif; text-align: center; font-style: normal; }
#drag { flex: 1; align-self: stretch; min-width: 40px; }
#list { height: 28px; padding: 0 8px; gap: 6px; margin-right: 4px; }
#list svg { width: 15px; height: 15px; }
.w { width: 46px; height: 40px; border-radius: 0; }
.w svg { width: 15px; height: 15px; }
#close:hover { background: #c42b1c; color: #fff; }
</style></head><body><div id="bar">
<div id="nav" hidden>
<button class="i" id="menu" data-cmd="menu" title="Menu">{DOTS}</button>
<button class="i" data-cmd="sidebar" title="Toggle sidebar">{SIDEBAR}</button>
<div class="gap"></div>
<button class="i" data-cmd="back" title="Back">{BACK}</button>
<button class="i" data-cmd="forward" title="Forward">{FORWARD}</button>
<button class="i" id="reload" data-cmd="reload" title="Reload"><span id="r">{RELOAD}</span><span id="s" hidden>{STOP}</span></button>
<div class="gap"></div>
</div>
<div id="marks"></div>
<div id="drag"></div>
<button id="list" data-cmd="bookmarks">{FOLDER}<span>Bookmarks</span></button>
<button class="w" data-cmd="min" title="Minimize">{MIN}</button>
<button class="w" data-cmd="max" title="Maximize">{MAX}</button>
<button class="w" id="close" data-cmd="close" title="Close">{CLOSE}</button>
</div><script>
const send = c => window.ipc.postMessage('rbz-ui:' + c);
const $ = id => document.getElementById(id);
document.addEventListener('click', e => {
  const b = e.target.closest('[data-cmd]');
  if (b) send(b.dataset.cmd);
});
document.addEventListener('contextmenu', e => e.preventDefault());
// Empty space moves the window; a double click maximizes it. The second
// click is counted here because moving the window swallows the first one.
let last = 0;
$('drag').addEventListener('mousedown', e => {
  if (e.button !== 0) return;
  const now = Date.now();
  if (now - last < 400) { last = 0; send('max'); } else { last = now; send('drag'); }
});
document.documentElement.addEventListener('mouseenter', () => send('enter'));
document.documentElement.addEventListener('mouseleave', () => send('leave'));
function fit() {
  const marks = $('marks');
  const room = marks.parentNode.clientWidth;
  let fixed = 0;
  for (const el of marks.parentNode.children)
    if (el !== marks && el.id !== 'drag') fixed += el.offsetWidth + 2;
  let left = room - fixed - 60;
  for (const m of marks.children) {
    m.style.display = '';
    const w = m.offsetWidth + 2;
    if (w > left) { m.style.display = 'none'; left = 0; } else left -= w;
  }
}
window.rbzUpdate = s => {
  $('nav').hidden = !s.nav;
  $('menu').classList.toggle('on', s.menu);
  $('list').classList.toggle('on', s.list);
  $('r').hidden = s.loading; $('s').hidden = !s.loading;
  $('reload').dataset.cmd = s.loading ? 'stop' : 'reload';
  const marks = $('marks');
  marks.textContent = '';
  s.marks.forEach(([url, label, site], n) => {
    const b = document.createElement('button');
    b.className = 'm'; b.dataset.cmd = 'open:' + n; b.title = url;
    const img = document.createElement('img');
    img.src = 'https://www.google.com/s2/favicons?sz=32&domain=' + encodeURIComponent(site);
    img.onerror = () => {
      const i = document.createElement('i');
      i.textContent = site.replace(/^www\./, '').charAt(0).toUpperCase();
      img.replaceWith(i);
    };
    const span = document.createElement('span');
    span.textContent = label;
    b.append(img, span);
    marks.append(b);
  });
  fit();
};
window.addEventListener('resize', fit);
send('ready');
</script></body></html>
"#;
