//! What a field may hold.

use crate::DEFINITION_FORMAT;
use crate::finding::Check;
use serde_json::Value;

const NOT_TEXT: &str = "is not text in quotes";
const NOT_A_NUMBER: &str = "is not a number without quotes";

#[derive(Clone, Copy)]
pub enum Kind {
    Text,
    /// Text that may be blank.
    AnyText,
    /// Who approved an exception. Blank is nobody yet.
    Approver,
    ShortName,
    FullId,
    ValidityCheck,
    OneOf(&'static [&'static str]),
    Path,
    Date,
    Format,
    Dollars,
    Points,
    /// A number above 0.
    Amount,
    /// A whole number, 0 or more.
    Count,
    /// A whole number, 1 or more.
    CountFrom1,
    Question,
    /// Where the planted text is: `case:<field>` or `adapter`.
    PlantedText,
    /// A list of texts, none of them blank.
    Texts,
    /// The same, with at least one.
    SomeTexts,
    /// A list of at least two texts, all different.
    Verdicts,
    /// Where an input is: `case:<field>` or `assertion:<field>`.
    Input,
    /// The same, or `value:<case id>`.
    Reference,
    /// A path, or `private:<name>`.
    ValidationSet,
    /// A table, whose own fields are checked apart.
    Table,
    /// A list of tables, each checked apart.
    Tables,
    /// Nothing: the field does not belong here, for the reason given.
    Refused(&'static str),
}

impl Kind {
    /// What is wrong with a value, to follow the field's name in a sentence.
    pub fn fault(self, value: &Value) -> Option<&'static str> {
        match self {
            Kind::Text => text_fault(value, |_| None),
            Kind::ShortName => text_fault(value, |text| {
                (!is_short_name(text)).then_some("is not a short name")
            }),
            Kind::AnyText => (!value.is_string()).then_some(NOT_TEXT),
            Kind::Approver => match value.as_str() {
                None => Some(NOT_TEXT),
                Some(text) => names_nobody(text.trim()).then_some("does not name anyone"),
            },
            Kind::FullId => text_fault(value, |text| {
                (!is_full_id(text)).then_some("is not an eval's full id")
            }),
            Kind::ValidityCheck => text_fault(value, |_| {
                let known = Check::validity_check(value).is_some();
                (!known).then_some("is not the name of a validity check")
            }),
            Kind::OneOf(names) => text_fault(value, |text| {
                (!names.contains(&text)).then_some("is not a name that can be used here")
            }),
            Kind::Path => text_fault(value, path_fault),
            // A TOML date arrives as text, so nobody is told to add quotes.
            Kind::Date if !value.is_string() => Some("is not a date"),
            Kind::Date => text_fault(value, |text| {
                (!is_date(text)).then_some("is not a real date")
            }),
            Kind::Format => match value.as_f64() {
                Some(number) if number == f64::from(DEFINITION_FORMAT) => None,
                Some(number) if number.fract() == 0.0 => {
                    Some("is a definition format that this version of Sonometer cannot read")
                }
                Some(_) => Some("is not a whole number"),
                None => Some(NOT_A_NUMBER),
            },
            Kind::Dollars => match value.as_f64() {
                Some(amount) if amount >= 0.0 => None,
                Some(_) => Some("is less than 0"),
                None => Some(NOT_A_NUMBER),
            },
            Kind::Points => match value.as_f64() {
                Some(width) if width <= 0.0 => Some("is not more than 0"),
                Some(width) if width > 100.0 => Some("is more than 100"),
                Some(_) => None,
                None => Some(NOT_A_NUMBER),
            },
            Kind::Amount => match value.as_f64() {
                Some(amount) if amount > 0.0 => None,
                Some(_) => Some("is not more than 0"),
                None => Some(NOT_A_NUMBER),
            },
            Kind::Count => whole_number_fault(value, 0.0, "is less than 0"),
            Kind::CountFrom1 => whole_number_fault(value, 1.0, "is less than 1"),
            Kind::Question => text_fault(value, |text| {
                (!text.trim_end().ends_with(['?', '？', '؟']))
                    .then_some("does not end in a question mark")
            }),
            Kind::PlantedText => text_fault(value, |text| {
                (text != "adapter" && !names_a_field(text, "case:"))
                    .then_some("does not say where the planted text is")
            }),
            Kind::Texts => texts_fault(value),
            Kind::SomeTexts if value.as_array().is_some_and(Vec::is_empty) => Some("is empty"),
            Kind::SomeTexts => texts_fault(value),
            Kind::Verdicts => texts_fault(value).or_else(|| {
                let verdicts = value.as_array()?;
                let is_repeat = |(index, it)| verdicts[..index].contains(it);
                if verdicts.len() < 2 {
                    Some("holds fewer than two texts")
                } else {
                    let mut verdicts = verdicts.iter().enumerate();
                    verdicts.any(is_repeat).then_some("holds one text twice")
                }
            }),
            Kind::Input => text_fault(value, |text| {
                (!is_input(text)).then_some("does not say which field holds it")
            }),
            Kind::Reference => text_fault(value, |text| {
                (!is_input(text) && !names_a_field(text, "value:"))
                    .then_some("does not say which case it is")
            }),
            Kind::ValidationSet => text_fault(value, |text| match text.strip_prefix("private:") {
                Some(name) => name
                    .trim()
                    .is_empty()
                    .then_some("is a private set with no name"),
                None => path_fault(text),
            }),
            Kind::Table => (!value.is_object()).then_some("is not a table"),
            Kind::Tables => {
                let is_right = |list: &Vec<Value>| list.iter().all(Value::is_object);
                (!value.as_array().is_some_and(is_right)).then_some("is not a list of tables")
            }
            Kind::Refused(why) => Some(why),
        }
    }
}

fn whole_number_fault(value: &Value, least: f64, below: &'static str) -> Option<&'static str> {
    match value.as_f64() {
        None => Some(NOT_A_NUMBER),
        Some(number) if number.fract() != 0.0 => Some("is not a whole number"),
        Some(number) => (number < least).then_some(below),
    }
}

fn texts_fault(value: &Value) -> Option<&'static str> {
    let Some(texts) = value
        .as_array()
        .and_then(|list| list.iter().map(Value::as_str).collect::<Option<Vec<_>>>())
    else {
        return Some("is not a list of texts in quotes");
    };
    texts
        .iter()
        .any(|text| text.trim().is_empty())
        .then_some("holds a blank text")
}

fn is_input(text: &str) -> bool {
    let mut sources = ["case:", "assertion:"].iter();
    sources.any(|source| names_a_field(text, source))
}

/// Whether anything but blanks follows the source.
fn names_a_field(text: &str, source: &str) -> bool {
    text.strip_prefix(source)
        .is_some_and(|field| !field.trim().is_empty())
}

fn text_fault(value: &Value, rule: impl Fn(&str) -> Option<&'static str>) -> Option<&'static str> {
    match value.as_str() {
        None => Some(NOT_TEXT),
        Some(text) if text.trim().is_empty() => Some("is blank"),
        Some(text) => rule(text),
    }
}

pub fn is_short_name(text: &str) -> bool {
    text.starts_with(|first: char| first.is_ascii_lowercase())
        && text
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// The project's name and the eval's, joined by a slash.
fn is_full_id(text: &str) -> bool {
    text.split_once('/')
        .is_some_and(|(project, eval)| is_short_name(project) && is_short_name(eval))
}

/// Reads `\` and `C:` as Windows does, so that no path gets out there either.
fn path_fault(path: &str) -> Option<&'static str> {
    let has_drive =
        path.starts_with(|first: char| first.is_ascii_alphabetic()) && path[1..].starts_with(':');
    if has_drive || path.starts_with(['/', '\\']) {
        return Some("does not start from the repository's root");
    }
    let depth = path
        .split(['/', '\\'])
        .try_fold(0_usize, |depth, part| match part {
            "" | "." => Some(depth),
            ".." => depth.checked_sub(1),
            _ => Some(depth + 1),
        });
    depth.is_none().then_some("leads outside the repository")
}

/// A TOML date, time, `nan` or `inf` arrives as text, and names nobody.
fn names_nobody(text: &str) -> bool {
    let is_odd_number = matches!(text.trim_start_matches(['+', '-']), "nan" | "inf");
    let has_no_letter = !text.is_empty() && !text.chars().any(char::is_alphabetic);
    is_odd_number || has_no_letter || is_date_and_time(text)
}

/// Whether nothing but a time follows a date. One with no letter in it is
/// known by that already.
fn is_date_and_time(text: &str) -> bool {
    let Some((date, time)) = text.split_at_checked("2026-12-26".len()) else {
        return false;
    };
    let is_time = time
        .strip_prefix(['T', 't', ' '])
        .is_some_and(|time| time.starts_with(|c: char| c.is_ascii_digit()));
    let is_plain = |c: char| c.is_ascii_digit() || ":.+-Zz".contains(c);
    is_date(date) && is_time && time[1..].chars().all(is_plain)
}

fn is_date(text: &str) -> bool {
    let number = |part: &str, digits: usize| {
        let written_right = part.len() == digits && part.chars().all(|c| c.is_ascii_digit());
        part.parse::<u32>().ok().filter(|_| written_right)
    };
    let [year, month, day] = text.split('-').collect::<Vec<_>>()[..] else {
        return false;
    };
    match (number(year, 4), number(month, 2), number(day, 2)) {
        (Some(year), Some(month), Some(day)) => (1..=days_in(year, month)).contains(&day),
        _ => false,
    }
}

fn days_in(year: u32, month: u32) -> u32 {
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 0,
    }
}
