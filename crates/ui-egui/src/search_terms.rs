//! The Assets panel's search words: every word must be found, in any order and in any of an asset's texts; `-word` leaves out what holds it; "quoted words" are found as one phrase

/// A parsed search: lowercase words that must be found and words that must not
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct SearchTerms {
    /// Each must be found in one of the texts
    wanted: Vec<String>,
    /// None may be found in any of the texts
    unwanted: Vec<String>,
}

impl SearchTerms {
    /// Reads `query`: words split at spaces, a `"` starts a phrase up to the next `"` (or the end), a leading `-` turns a word or phrase into one to leave out
    pub(crate) fn parse(query: &str) -> Self {
        let mut terms = Self::default();
        let mut rest = query.trim_start();
        while !rest.is_empty() {
            let (unwanted, word) = match rest.strip_prefix('-') {
                Some(word) => (true, word),
                None => (false, rest),
            };
            let (term, after) = match word.strip_prefix('"') {
                Some(phrase) => phrase.split_once('"').unwrap_or((phrase, "")),
                None => word.split_once(char::is_whitespace).unwrap_or((word, "")),
            };
            let term = term.trim().to_lowercase();
            if !term.is_empty() {
                if unwanted { &mut terms.unwanted } else { &mut terms.wanted }.push(term);
            }
            rest = after.trim_start();
        }
        terms
    }

    /// Whether the search has no words: everything matches
    pub(crate) fn is_empty(&self) -> bool {
        self.wanted.is_empty() && self.unwanted.is_empty()
    }

    /// Whether every wanted word is in one of `texts` and no unwanted word is in any of them
    pub(crate) fn matches<'a, Texts>(&self, texts: Texts) -> bool
    where
        Texts: IntoIterator<Item = &'a str>,
        Texts::IntoIter: Clone,
    {
        if self.is_empty() {
            return true;
        }

        let texts = texts.into_iter();
        let found = |term: &String| texts.clone().any(|text| holds(text, term));
        self.wanted.iter().all(found) && !self.unwanted.iter().any(found)
    }
}

/// Whether `text`, lowercased as [`str::to_lowercase`] does, holds `term` (lowercase); ASCII text is compared in place, so a search makes no lowercase copy of every asset's texts each frame
fn holds(text: &str, term: &str) -> bool {
    if !text.is_ascii() {
        return text.to_lowercase().contains(term);
    }

    term.is_empty() || text.as_bytes().windows(term.len()).any(|window| window.eq_ignore_ascii_case(term.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finds(query: &str, texts: &[&str]) -> bool {
        SearchTerms::parse(query).matches(texts.iter().copied())
    }

    #[test]
    fn every_word_is_found_in_any_order_across_the_texts() {
        assert!(finds("metal rust", &["Rusty metal plate"]));
        assert!(finds("RUST metal", &["Rust", "Metal"]), "one word in the name, one in the category");
        assert!(!finds("rust wood", &["Rust", "Metal"]), "a word found nowhere hides the asset");
        assert!(finds("  ", &["Anything"]));
    }

    #[test]
    fn a_minus_word_leaves_out_what_holds_it() {
        assert!(finds("rust -edge", &["Rust", "Metal"]));
        assert!(!finds("rust -edge", &["Rust edge wear", "Metal"]));
        assert!(!finds("-metal", &["Rust", "Metal"]), "an unwanted word in any text");
        assert!(finds("-", &["Rust"]), "a lone minus is no word");
    }

    #[test]
    fn quoted_words_are_one_phrase() {
        assert!(finds("\"edge wear\"", &["Edge wear soft"]));
        assert!(!finds("\"wear edge\"", &["Edge wear soft"]), "a phrase keeps its order");
        assert!(finds("wear edge", &["Edge wear soft"]));
        assert!(!finds("rust -\"edge wear\"", &["Rust edge wear"]));
        assert!(finds("rust -\"edge wear\"", &["Rust edge"]));
        assert!(finds("\"edge we", &["Edge wear"]), "an unclosed quote runs to the end");
    }

    #[test]
    fn letters_beyond_ascii_are_found_as_their_lowercase() {
        assert!(finds("grün", &["ÜBERZUG Grün"]));
        assert!(finds("ΚΟΣΜΟΣ", &["ΚΟΣΜΟΣ"]), "a word's last Σ lowercases as in the name");
        assert!(!finds("grun", &["Grün"]), "an accent is part of the letter");
        assert!(!finds("ü", &["Uber"]), "an ASCII name never holds a letter beyond ASCII");
    }
}
