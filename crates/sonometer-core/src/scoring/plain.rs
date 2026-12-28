//! Whether one text appears in another, whatever their spacing, letter case
//! and Markdown marks.

use unicode_normalization::UnicodeNormalization;
use unicode_properties::{GeneralCategory, UnicodeGeneralCategory};

/// A text to look for, made plain. There is always something left of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sought(String);

impl Sought {
    /// Nothing, when nothing is left of the text once it is plain.
    pub fn new(text: &str) -> Option<Self> {
        Some(plain(text)).filter(|text| !text.is_empty()).map(Self)
    }

    /// Whether it appears in a text. A number isn't found inside a longer one.
    pub fn appears_in(&self, text: &str) -> bool {
        let text = plain(text);
        // Every place, and not only those that don't overlap: the first may be
        // inside a longer number and the next one not.
        text.char_indices().any(|(at, _)| {
            let (before, rest) = text.split_at(at);
            rest.strip_prefix(&self.0)
                .is_some_and(|after| !self.is_cut_from_a_number(before, after))
        })
    }

    fn is_cut_from_a_number(&self, before: &str, after: &str) -> bool {
        self.0.starts_with(is_digit) && number_goes_on(before.chars().rev())
            || self.0.ends_with(is_digit) && number_goes_on(after.chars())
    }
}

/// Whether what stands next to a digit belongs to the same number. A comma or
/// a point does when a digit follows it.
fn number_goes_on(mut next: impl Iterator<Item = char>) -> bool {
    match next.next() {
        Some(',' | '.') => next.next().is_some_and(is_digit),
        next => next.is_some_and(is_digit),
    }
}

fn is_digit(c: char) -> bool {
    c.general_category() == GeneralCategory::DecimalNumber
}

fn plain(text: &str) -> String {
    let seen: String = text.nfkc().filter(|c| !is_unseen(*c)).collect();
    let words: Vec<&str> = seen.split_whitespace().collect();
    words
        .join(" ")
        .chars()
        .flat_map(without_case)
        .nfkc()
        .collect()
}

/// Invisible format characters, and the marks that Markdown takes away.
fn is_unseen(c: char) -> bool {
    matches!(c, '*' | '_' | '`' | '~') || c.general_category() == GeneralCategory::Format
}

/// Joins the letters that Unicode case folding joins, such as `SS` and `ß`, and
/// the dotless `ı` with `i`. It takes both: the capital `ẞ` has only `ß` as its
/// lower case, and only that one becomes `SS`.
fn without_case(c: char) -> impl Iterator<Item = char> {
    c.to_lowercase().flat_map(char::to_uppercase)
}
