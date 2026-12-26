//! The terms test: no words that `GLOSSARY.md` has replaced. The words are
//! read from its table, so a new one there is covered at once.

const GLOSSARY: &str = include_str!("../../../../GLOSSARY.md");

pub fn assert_plain(text: &str) {
    assert_eq!(replaced_words(text), Vec::<String>::new(), "in: {text}");
}

/// The replaced words that a text holds, as whole words, in any letter case
/// or in the plural.
pub fn replaced_words(text: &str) -> Vec<String> {
    let text = words(text);
    replaced()
        .into_iter()
        .filter(|term| {
            let term = words(term);
            text.windows(term.len()).any(|found| same(found, &term))
        })
        .collect()
}

fn replaced() -> Vec<String> {
    let (_, table) = GLOSSARY
        .split_once("## Words not to use")
        .unwrap_or_default();
    table
        .lines()
        .filter_map(|line| line.strip_prefix("| ")?.split(" | ").next())
        .filter(|term| *term != "Don't say" && !term.starts_with('-'))
        .map(str::to_string)
        .collect()
}

fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect()
}

fn same(found: &[String], term: &[String]) -> bool {
    let plural = |word: &str, of: &str| {
        word == format!("{of}s")
            || word == format!("{of}es")
            || (of, word) == ("criterion", "criteria")
    };
    match (found.split_last(), term.split_last()) {
        (Some((found_last, found)), Some((term_last, term))) => {
            found == term && (found_last == term_last || plural(found_last, term_last))
        }
        _ => false,
    }
}
