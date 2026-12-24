//! Site icons for the sidebar, fetched once per site and cached on disk so
//! pinned tabs show their icons straight away, even before they load.

use std::path::PathBuf;

fn cache_path(host: &str) -> Option<PathBuf> {
    let safe: String = host
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    Some(
        crate::config_dir()?
            .join("favicons")
            .join(format!("{safe}.png")),
    )
}

/// The icon for `host` as image bytes, from the cache or the network.
/// Blocking: call it off the UI thread.
pub fn get(host: &str) -> Option<Vec<u8>> {
    if host.is_empty() {
        return None;
    }
    let path = cache_path(host);
    if let Some(bytes) = path.as_ref().and_then(|p| std::fs::read(p).ok()) {
        return Some(bytes);
    }
    let bytes = download(&format!(
        "https://www.google.com/s2/favicons?domain={host}&sz=64"
    ))?;
    if let Some(path) = path {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(path, &bytes);
    }
    Some(bytes)
}

fn download(url: &str) -> Option<Vec<u8>> {
    let mut command = std::process::Command::new("curl");
    command.args(["--fail", "--silent", "--location", "--max-time", "15", url]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let output = command.output().ok()?;
    (output.status.success() && !output.stdout.is_empty()).then_some(output.stdout)
}
