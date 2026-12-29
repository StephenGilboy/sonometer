//! The way a quote or a line break is written inside JSON.

use std::iter::Peekable;
use std::str::Chars;

/// The text with each escape of JSON taken away once, and that of a single
/// quote, which Python writes. A backslash before anything else stays. The text
/// needn't be JSON as a whole, because an adapter may put a heading before it,
/// cut it short or write several pieces.
pub fn without_escapes(text: &str) -> String {
    let mut without = String::with_capacity(text.len());
    let mut rest = text.chars().peekable();
    while let Some(c) = rest.next() {
        let escaped = rest.peek().copied().filter(|_| c == '\\');
        let stands_for = match escaped {
            Some(it @ ('"' | '\\' | '/' | '\'')) => Some(it),
            Some('n') => Some('\n'),
            Some('r') => Some('\r'),
            Some('t') => Some('\t'),
            Some('b') => Some('\u{8}'),
            Some('f') => Some('\u{c}'),
            Some('u') => {
                if let Some((it, after)) = by_number(&rest) {
                    without.push(it);
                    rest = after;
                    continue;
                }
                None
            }
            _ => None,
        };
        without.push(stands_for.unwrap_or(c));
        if stands_for.is_some() {
            rest.next();
        }
    }
    without
}

/// The character of `u` and four digits, or of two such halves in a row, and
/// what comes after it. Half of a pair on its own is no character.
fn by_number<'a>(from_u: &Peekable<Chars<'a>>) -> Option<(char, Peekable<Chars<'a>>)> {
    let mut rest = from_u.clone();
    let first = unit(&mut rest)?;
    if let Some(it) = char::from_u32(first) {
        return Some((it, rest));
    }
    let mut after = rest.clone();
    let second = (after.next() == Some('\\')).then(|| unit(&mut after));
    let second = second.flatten().and_then(|it| u16::try_from(it).ok());
    let pair = [u16::try_from(first).ok()?, second.unwrap_or_default()];
    match char::decode_utf16(pair).next()? {
        Ok(it) => Some((it, after)),
        Err(_) => Some((char::REPLACEMENT_CHARACTER, rest)),
    }
}

fn unit(rest: &mut Peekable<Chars>) -> Option<u32> {
    if rest.next() != Some('u') {
        return None;
    }
    let digits: String = rest.take(4).collect();
    let are_digits = digits.len() == 4 && digits.chars().all(|c| c.is_ascii_hexdigit());
    u32::from_str_radix(&digits, 16).ok().filter(|_| are_digits)
}
