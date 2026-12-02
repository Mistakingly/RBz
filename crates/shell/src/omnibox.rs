//! The address bar's editing state: what was typed, the inline autofill,
//! and the dropdown of suggestions. Used by the sidebar address bar and by
//! the centered command bar.

use rbz_engine::normalize_input;

use crate::history::{History, Suggestion};

const MAX_SUGGESTIONS: usize = 8;

#[derive(Debug, Default)]
pub struct Omnibox {
    /// What the field shows, including any autofilled part.
    pub value: String,
    /// What the user typed themselves.
    typed: String,
    /// Where Enter goes while the autofill is showing.
    autofill_url: Option<String>,
    pub suggestions: Vec<Suggestion>,
    /// The dropdown row picked with the arrow keys.
    pub selected: Option<usize>,
}

impl Omnibox {
    pub fn new(history: &History) -> Self {
        Self {
            suggestions: history.suggest("", MAX_SUGGESTIONS),
            ..Self::default()
        }
    }

    /// Handles an edit. Returns the range to select when text was
    /// autofilled, so typing on replaces the suggested part.
    pub fn input(&mut self, value: String, history: &History) -> Option<(usize, usize)> {
        // Only autofill when the user added characters, never on delete.
        let extended = value.len() > self.typed.len() && value.starts_with(&self.typed);
        self.typed = value.clone();
        self.value = value;
        self.autofill_url = None;
        self.selected = None;
        self.suggestions = history.suggest(&self.typed, MAX_SUGGESTIONS);

        if !extended {
            return None;
        }
        let (shown, url) = history.autofill(&self.typed)?;
        let typed_chars = self.typed.chars().count();
        // Keep the user's own letters and case; append the rest.
        let rest: String = shown.chars().skip(typed_chars).collect();
        if rest.is_empty() {
            self.autofill_url = Some(url);
            return None;
        }
        self.value = format!("{}{rest}", self.typed);
        self.autofill_url = Some(url);
        Some((typed_chars, self.value.chars().count()))
    }

    /// Moves the dropdown selection by `step`, wrapping around.
    pub fn move_selection(&mut self, step: i32) {
        let count = self.suggestions.len();
        if count == 0 {
            return;
        }
        self.selected = Some(match (self.selected, step > 0) {
            (None, true) => 0,
            (None, false) => count - 1,
            (Some(i), true) => (i + 1) % count,
            (Some(i), false) => (i + count - 1) % count,
        });
    }

    /// Where pressing Enter should go.
    pub fn target(&self) -> String {
        if let Some(suggestion) = self.selected.and_then(|i| self.suggestions.get(i)) {
            return suggestion_url(suggestion);
        }
        match &self.autofill_url {
            Some(url) => url.clone(),
            None => normalize_input(&self.value),
        }
    }
}

pub fn suggestion_url(suggestion: &Suggestion) -> String {
    match suggestion {
        Suggestion::Search(terms) => normalize_input(terms),
        Suggestion::Page { url, .. } => url.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn history() -> History {
        let mut h = History::default();
        h.record_visit("https://www.youtube.com/", "YouTube");
        h.record_visit("https://www.youtube.com/", "YouTube");
        h
    }

    #[test]
    fn autofills_while_typing_and_not_on_delete() {
        let h = history();
        let mut o = Omnibox::default();
        assert_eq!(o.input("y".into(), &h), Some((1, 11)));
        assert_eq!(o.value, "youtube.com");
        assert_eq!(o.target(), "https://www.youtube.com/");

        // Typing the next letter replaces the selection with it.
        assert_eq!(o.input("yo".into(), &h), Some((2, 11)));

        // Backspace removes the suggestion and does not bring it back.
        assert_eq!(o.input("y".into(), &h), None);
        assert_eq!(o.value, "y");
    }

    #[test]
    fn arrow_keys_pick_a_suggestion() {
        let h = history();
        let mut o = Omnibox::default();
        o.input("you".into(), &h);
        o.move_selection(1);
        assert_eq!(o.target(), "https://www.youtube.com/");
    }

    #[test]
    fn plain_text_becomes_a_search() {
        let h = history();
        let mut o = Omnibox::default();
        o.input("rust browser".into(), &h);
        assert_eq!(o.target(), "https://www.google.com/search?q=rust+browser");
    }
}
