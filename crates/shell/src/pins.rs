//! Pinned tabs, saved across restarts in a small tab-separated file:
//! one `url<TAB>title` line per pinned tab.

use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    pub url: String,
    pub title: String,
}

fn file() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    }?;
    Some(base.join("RBz").join("pinned.tsv"))
}

pub fn load() -> Vec<Pin> {
    file()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .map(|text| parse(&text))
        .unwrap_or_default()
}

pub fn save(pins: &[Pin]) {
    let Some(path) = file() else { return };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(err) = std::fs::write(&path, serialize(pins)) {
        eprintln!(
            "rbz: could not save pinned tabs to {}: {err}",
            path.display()
        );
    }
}

fn clean(field: &str) -> String {
    field.replace(['\t', '\n', '\r'], " ")
}

fn serialize(pins: &[Pin]) -> String {
    pins.iter()
        .map(|p| format!("{}\t{}\n", clean(&p.url), clean(&p.title)))
        .collect()
}

fn parse(text: &str) -> Vec<Pin> {
    text.lines()
        .filter_map(|line| {
            let (url, title) = line.split_once('\t').unwrap_or((line, ""));
            let url = url.trim();
            (!url.is_empty()).then(|| Pin {
                url: url.to_string(),
                title: title.to_string(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        let pins = vec![
            Pin {
                url: "https://www.youtube.com/".into(),
                title: "YouTube".into(),
            },
            Pin {
                url: "https://mail.google.com/".into(),
                title: String::new(),
            },
        ];
        assert_eq!(parse(&serialize(&pins)), pins);
    }

    #[test]
    fn tabs_in_titles_do_not_break_lines() {
        let pins = vec![Pin {
            url: "https://a.example/".into(),
            title: "one\ttwo\nthree".into(),
        }];
        assert_eq!(parse(&serialize(&pins))[0].title, "one two three");
    }

    #[test]
    fn skips_blank_lines() {
        assert_eq!(parse("\n  \nhttps://x.example/\n").len(), 1);
    }
}
