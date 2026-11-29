//! Browsing history, kept in memory and in an append-only log file.
//!
//! Each line of `history.tsv` is either a visit, `V<TAB>time<TAB>url`, or a
//! title for the visit at that time, `T<TAB>time<TAB>title`. Appending keeps
//! each page load to one small write; the file is compacted on start-up.

use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// Visits kept; older ones are dropped when the file is compacted.
const MAX_ENTRIES: usize = 5000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Seconds since the Unix epoch.
    pub time: u64,
    pub url: String,
    pub title: String,
}

#[derive(Debug, Default)]
pub struct History {
    /// Oldest first.
    entries: Vec<Entry>,
    path: Option<PathBuf>,
}

impl History {
    pub fn load() -> Self {
        let path = crate::config_dir().map(|dir| dir.join("history.tsv"));
        let entries = path
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|text| parse(&text))
            .unwrap_or_default();
        let history = Self { entries, path };
        history.compact();
        history
    }

    /// Newest first.
    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().rev()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Records a finished page load. Reloads of the page just visited are
    /// not recorded again.
    pub fn record_visit(&mut self, url: &str, title: &str) {
        if !url.starts_with("http://") && !url.starts_with("https://") {
            return;
        }
        if self.entries.last().is_some_and(|e| e.url == url) {
            return;
        }
        let mut time = now();
        // Keep times unique: a title update finds its visit by time.
        if let Some(last) = self.entries.last() {
            time = time.max(last.time + 1);
        }
        self.entries.push(Entry {
            time,
            url: url.to_string(),
            title: String::new(),
        });
        self.append(&format!("V\t{time}\t{}\n", clean(url)));
        self.record_title(url, title);
    }

    /// Sets the title of the most recent visit to `url`.
    pub fn record_title(&mut self, url: &str, title: &str) {
        let Some(entry) = self
            .entries
            .iter_mut()
            .rev()
            .take(50)
            .find(|e| e.url == url)
        else {
            return;
        };
        if entry.title == title || title.is_empty() {
            return;
        }
        entry.title = title.to_string();
        let line = format!("T\t{}\t{}\n", entry.time, clean(title));
        self.append(&line);
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        if let Some(path) = &self.path {
            let _ = std::fs::remove_file(path);
        }
    }

    fn append(&self, line: &str) {
        let Some(path) = &self.path else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path);
        if let Ok(mut file) = file {
            let _ = file.write_all(line.as_bytes());
        }
    }

    /// Rewrites the file with one line per visit, keeping the newest ones.
    fn compact(&self) {
        let Some(path) = &self.path else { return };
        if self.entries.is_empty() {
            return;
        }
        let _ = std::fs::write(path, serialize(&self.entries));
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn clean(field: &str) -> String {
    field.replace(['\t', '\n', '\r'], " ")
}

fn serialize(entries: &[Entry]) -> String {
    let mut out = String::new();
    for e in entries {
        out.push_str(&format!("V\t{}\t{}\n", e.time, clean(&e.url)));
        if !e.title.is_empty() {
            out.push_str(&format!("T\t{}\t{}\n", e.time, clean(&e.title)));
        }
    }
    out
}

fn parse(text: &str) -> Vec<Entry> {
    let mut entries: Vec<Entry> = Vec::new();
    for line in text.lines() {
        let mut parts = line.splitn(3, '\t');
        let (Some(kind), Some(time), Some(value)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let Ok(time) = time.parse::<u64>() else {
            continue;
        };
        match kind {
            "V" => entries.push(Entry {
                time,
                url: value.to_string(),
                title: String::new(),
            }),
            "T" => {
                if let Some(entry) = entries.iter_mut().rev().find(|e| e.time == time) {
                    entry.title = value.to_string();
                }
            }
            _ => {}
        }
    }
    let excess = entries.len().saturating_sub(MAX_ENTRIES);
    entries.drain(..excess);
    entries
}

/// Readable relative time for the history list.
pub fn ago(time: u64) -> String {
    let secs = now().saturating_sub(time);
    match secs {
        0..=59 => "just now".to_string(),
        60..=3599 => format!("{} min ago", secs / 60),
        3600..=86_399 => format!("{} h ago", secs / 3600),
        _ => format!("{} d ago", secs / 86_400),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory() -> History {
        History::default()
    }

    #[test]
    fn records_visits_and_titles() {
        let mut h = memory();
        h.record_visit("https://a.example/", "");
        h.record_title("https://a.example/", "A");
        h.record_visit("https://b.example/", "");
        let list: Vec<_> = h
            .entries()
            .map(|e| (e.url.as_str(), e.title.as_str()))
            .collect();
        assert_eq!(
            list,
            [("https://b.example/", ""), ("https://a.example/", "A")]
        );
    }

    #[test]
    fn skips_reloads_and_non_web_pages() {
        let mut h = memory();
        h.record_visit("https://a.example/", "A");
        h.record_visit("https://a.example/", "A");
        h.record_visit("about:blank", "");
        h.record_visit("file:///tmp/x.html", "");
        assert_eq!(h.entries().count(), 1);
    }

    #[test]
    fn log_round_trips_with_title_updates() {
        let log =
            "V\t10\thttps://a.example/\nV\t11\thttps://b.example/\nT\t10\tA\nT\t11\tB\nT\t11\tB2\n";
        let entries = parse(log);
        assert_eq!(entries[0].title, "A");
        assert_eq!(entries[1].title, "B2");
        assert_eq!(parse(&serialize(&entries)), entries);
    }

    #[test]
    fn keeps_only_the_newest_entries() {
        let log: String = (0..MAX_ENTRIES + 10)
            .map(|i| format!("V\t{i}\thttps://x.example/{i}\n"))
            .collect();
        let entries = parse(&log);
        assert_eq!(entries.len(), MAX_ENTRIES);
        assert_eq!(entries[0].time, 10);
    }
}
