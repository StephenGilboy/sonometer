//! Whether one text appears in another, whatever their spacing, letter case
//! and Markdown marks.

use unicode_normalization::UnicodeNormalization;
use unicode_properties::{GeneralCategory, UnicodeGeneralCategory};

/// A text to look for, made plain. There is always something left of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sought(Vec<char>);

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
        (0..text.len()).any(|at| {
            let (before, rest) = text.split_at(at);
            rest.split_at_checked(self.0.len())
                .is_some_and(|(here, after)| {
                    here.iter().map(lowered).eq(self.0.iter().map(lowered))
                        && !is_cut_from_a_number(before, here, after)
                })
        })
    }
}

/// Whether what was found is a part of a longer number. It is asked of what
/// stands in the text and not of what was looked for, because only one of the
/// two may be a raised digit.
fn is_cut_from_a_number(before: &[char], here: &[char], after: &[char]) -> bool {
    here.first().is_some_and(is_digit) && number_goes_on(before.iter().rev())
        || here.last().is_some_and(is_digit) && number_goes_on(after.iter())
}

/// Whether what stands next to a digit belongs to the same number. A comma or
/// a point does when a digit follows it.
fn number_goes_on<'a>(mut next: impl Iterator<Item = &'a char>) -> bool {
    match next.next() {
        Some(',' | '.') => next.next().is_some_and(is_digit),
        next => next.is_some_and(is_digit),
    }
}

fn is_digit(c: &char) -> bool {
    c.general_category() == GeneralCategory::DecimalNumber
}

/// A digit that is raised, lowered or in a circle, such as `²`, isn't part of
/// the number beside it. While texts are compared, it is one of the characters
/// from here on, which Unicode keeps out of texts for a program's own use.
const RAISED_ZERO: u32 = 0xFDD0;

/// The characters that `c` stands for, with such a digit marked as raised.
fn raised(c: char) -> Vec<char> {
    let digits = |c: char| -> Option<Vec<char>> {
        c.nfkc()
            .map(|digit| char::from_u32(RAISED_ZERO + digit.to_digit(10)?))
            .collect()
    };
    match c.general_category() {
        GeneralCategory::OtherNumber => digits(c).unwrap_or_else(|| vec![c]),
        _ => vec![c],
    }
}

/// The digit that a raised one is, and any other character as it is.
fn lowered(c: &char) -> char {
    u32::from(*c)
        .checked_sub(RAISED_ZERO)
        .and_then(|digit| char::from_digit(digit, 10))
        .unwrap_or(*c)
}

fn plain(text: &str) -> Vec<char> {
    let seen: String = text
        .chars()
        .flat_map(raised)
        .nfkc()
        .filter(|c| !is_unseen(*c))
        .collect();
    let words: Vec<&str> = seen.split_whitespace().collect();
    words
        .join(" ")
        .chars()
        .flat_map(without_case)
        .nfkc()
        .collect()
}

/// The marks that Markdown takes away, and what is invisible: the category Cf
/// and Unicode's `Default_Ignorable_Code_Point`. The crate doesn't have that
/// one, so what it holds beside Cf is written out. NFKC has already turned its
/// two other Hangul fillers into U+1160.
fn is_unseen(c: char) -> bool {
    matches!(c, '*' | '_' | '`' | '~')
        || c.general_category() == GeneralCategory::Format
        || matches!(
            c,
            '\u{34f}'
                | '\u{115f}'..='\u{1160}'
                | '\u{17b4}'..='\u{17b5}'
                | '\u{180b}'..='\u{180f}'
                | '\u{2065}'
                | '\u{fe00}'..='\u{fe0f}'
                | '\u{fff0}'..='\u{fff8}'
                | '\u{e0000}'..='\u{e0fff}'
        )
}

/// Joins the letters that Unicode case folding joins, such as `SS` and `ß`, and
/// the dotless `ı` with `i`. It takes both: the capital `ẞ` has only `ß` as its
/// lower case, and only that one becomes `SS`.
fn without_case(c: char) -> impl Iterator<Item = char> {
    c.to_lowercase().flat_map(char::to_uppercase)
}
