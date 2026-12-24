//! User preferences, saved as `key<TAB>value` lines in settings.tsv.

use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchEngine {
    Google,
    DuckDuckGo,
    Bing,
}

impl SearchEngine {
    pub const ALL: [SearchEngine; 3] = [Self::Google, Self::DuckDuckGo, Self::Bing];

    pub fn name(self) -> &'static str {
        match self {
            Self::Google => "Google",
            Self::DuckDuckGo => "DuckDuckGo",
            Self::Bing => "Bing",
        }
    }

    /// The search address that the query is appended to.
    pub fn url(self) -> &'static str {
        match self {
            Self::Google => "https://www.google.com/search?q=",
            Self::DuckDuckGo => "https://duckduckgo.com/?q=",
            Self::Bing => "https://www.bing.com/search?q=",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Google => "google",
            Self::DuckDuckGo => "duckduckgo",
            Self::Bing => "bing",
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|e| e.key() == key)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub search: SearchEngine,
    pub home: String,
    pub block_ads: bool,
    /// Pause videos (except YouTube) when switching away from their tab.
    pub pause_background_video: bool,
    /// Hide the toolbar until the mouse reaches the top of the window.
    pub compact_toolbar: bool,
    /// Tab sharing (see partner.rs): the relay's address and the pairing
    /// code both browsers use; sharing is off while either is empty.
    pub share_relay: String,
    pub share_code: String,
    /// This browser's id on the relay.
    pub share_device: String,
    /// The name the partner sees.
    pub share_name: String,
    pub share_paused: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            search: SearchEngine::Google,
            home: "https://www.google.com".to_string(),
            block_ads: true,
            pause_background_video: true,
            compact_toolbar: true,
            share_relay: String::new(),
            share_code: String::new(),
            share_device: String::new(),
            share_name: crate::partner::default_name(),
            share_paused: false,
        }
    }
}

fn path() -> Option<PathBuf> {
    crate::config_dir().map(|dir| dir.join("settings.tsv"))
}

impl Settings {
    pub fn load() -> Self {
        path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|text| parse(&text))
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(path) = path() else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(path, serialize(self));
    }
}

fn serialize(s: &Settings) -> String {
    format!(
        "search\t{}\nhome\t{}\nblock_ads\t{}\npause_background_video\t{}\ncompact_toolbar\t{}\nshare_relay\t{}\nshare_code\t{}\nshare_device\t{}\nshare_name\t{}\nshare_paused\t{}\n",
        s.search.key(),
        s.home.replace(['\t', '\n', '\r'], ""),
        s.block_ads,
        s.pause_background_video,
        s.compact_toolbar,
        s.share_relay.replace(['\t', '\n', '\r'], ""),
        s.share_code.replace(['\t', '\n', '\r'], ""),
        s.share_device.replace(['\t', '\n', '\r'], ""),
        s.share_name.replace(['\t', '\n', '\r'], ""),
        s.share_paused
    )
}

fn parse(text: &str) -> Settings {
    let mut settings = Settings::default();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('\t') else {
            continue;
        };
        let value = value.trim();
        match key {
            "search" => {
                if let Some(engine) = SearchEngine::from_key(value) {
                    settings.search = engine;
                }
            }
            "home" if !value.is_empty() => settings.home = value.to_string(),
            "block_ads" => settings.block_ads = value != "false",
            "pause_background_video" => settings.pause_background_video = value != "false",
            "compact_toolbar" => settings.compact_toolbar = value != "false",
            "share_relay" => settings.share_relay = value.to_string(),
            "share_code" => settings.share_code = value.to_string(),
            "share_device" => settings.share_device = value.to_string(),
            "share_name" if !value.is_empty() => settings.share_name = value.to_string(),
            "share_paused" => settings.share_paused = value == "true",
            _ => {}
        }
    }
    settings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        let settings = Settings {
            search: SearchEngine::Bing,
            home: "https://example.org".into(),
            block_ads: false,
            pause_background_video: false,
            compact_toolbar: false,
            share_relay: "https://x.firebaseio.com".into(),
            share_code: "rbz-abc".into(),
            share_device: "0a1b".into(),
            share_name: "Anna".into(),
            share_paused: true,
        };
        assert_eq!(parse(&serialize(&settings)), settings);
        assert_eq!(parse("junk\nsearch\tnope\n"), Settings::default());
    }
}
