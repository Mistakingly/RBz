//! Page zoom, remembered per site like other browsers.

use std::collections::HashMap;
use std::path::PathBuf;

/// The zoom steps Chrome and Edge use.
const LEVELS: [f64; 17] = [
    0.25, 0.33, 0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0, 4.0, 5.0,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    In,
    Out,
    Reset,
}

#[derive(Debug, Default)]
pub struct Zoom {
    levels: HashMap<String, f64>,
    path: Option<PathBuf>,
}

impl Zoom {
    pub fn load() -> Self {
        let path = crate::config_dir().map(|dir| dir.join("zoom.tsv"));
        let levels = path
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|text| parse(&text))
            .unwrap_or_default();
        Self { levels, path }
    }

    /// The zoom for `site` (1.0 when it was never changed).
    pub fn level(&self, site: &str) -> f64 {
        self.levels.get(site).copied().unwrap_or(1.0)
    }

    /// Changes the zoom for `site` and returns the new level.
    pub fn apply(&mut self, site: &str, step: Step) -> f64 {
        let current = self.level(site);
        let next = match step {
            Step::Reset => 1.0,
            Step::In => LEVELS
                .iter()
                .copied()
                .find(|&l| l > current + 0.001)
                .unwrap_or(current),
            Step::Out => LEVELS
                .iter()
                .rev()
                .copied()
                .find(|&l| l < current - 0.001)
                .unwrap_or(current),
        };
        if site.is_empty() {
            return next;
        }
        if (next - 1.0).abs() < 0.001 {
            self.levels.remove(site);
        } else {
            self.levels.insert(site.to_string(), next);
        }
        self.save();
        next
    }

    /// Forgets every site's zoom.
    pub fn reset_all(&mut self) {
        self.levels.clear();
        self.save();
    }

    fn save(&self) {
        let Some(path) = &self.path else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let mut sites: Vec<_> = self.levels.iter().collect();
        sites.sort_by(|a, b| a.0.cmp(b.0));
        let text: String = sites
            .into_iter()
            .map(|(site, level)| format!("{site}\t{level}\n"))
            .collect();
        let _ = std::fs::write(path, text);
    }
}

fn parse(text: &str) -> HashMap<String, f64> {
    text.lines()
        .filter_map(|line| {
            let (site, level) = line.split_once('\t')?;
            let level: f64 = level.trim().parse().ok()?;
            (level > 0.0).then(|| (site.to_string(), level))
        })
        .collect()
}

/// "110%" style label.
pub fn percent(level: f64) -> String {
    format!("{}%", (level * 100.0).round())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_through_levels_per_site() {
        let mut zoom = Zoom::default();
        assert_eq!(zoom.apply("a.com", Step::In), 1.1);
        assert_eq!(zoom.apply("a.com", Step::In), 1.25);
        assert_eq!(zoom.level("b.com"), 1.0);
        assert_eq!(zoom.apply("a.com", Step::Out), 1.1);
        assert_eq!(zoom.apply("a.com", Step::Reset), 1.0);
        assert_eq!(zoom.apply("b.com", Step::Out), 0.9);
        for _ in 0..20 {
            zoom.apply("b.com", Step::Out);
        }
        assert_eq!(zoom.level("b.com"), 0.25);
    }

    #[test]
    fn parses_saved_levels() {
        let levels = parse("a.com\t1.25\nbad\nb.com\tx\n");
        assert_eq!(levels.len(), 1);
        assert_eq!(levels["a.com"], 1.25);
        assert_eq!(percent(1.25), "125%");
    }
}
