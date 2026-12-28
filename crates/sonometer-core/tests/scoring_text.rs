//! Whether one text appears in another.

use sonometer_core::scoring::Sought;
use unicode_normalization::UnicodeNormalization;

/// Nothing, when there is nothing to look for.
fn appears(sought: &str, text: &str) -> Option<bool> {
    Some(Sought::new(sought)?.appears_in(text))
}

#[track_caller]
fn found(sought: &str, text: &str) {
    assert_eq!(appears(sought, text), Some(true), "{sought:?} in {text:?}");
}

#[track_caller]
fn not_found(sought: &str, text: &str) {
    assert_eq!(appears(sought, text), Some(false), "{sought:?} in {text:?}");
}

#[test]
fn spacing_letter_case_marks_and_invisible_characters_hide_nothing() {
    let sought = "the lighthouse sells umbrellas";
    for text in [
        "The  **Lighthouse**\nsells umbrellas",
        "the light\u{200b}house sells umbrellas",
        "the light\u{ad}house sells umbrellas",
        "ｔｈｅ　ｌｉｇｈｔｈｏｕｓｅ　ｓｅｌｌｓ　ｕｍｂｒｅｌｌａｓ",
        "the\u{a0}lighthouse\tsells\r\n\r\numbrellas",
        "Yes: _the_ `lighthouse` ~~sells~~ *umbrellas*!",
        "the ＊＊lighthouse＊＊ sells umbrellas",
        "THE LIGHTHOUSE SELLS UMBRELLAS",
    ] {
        found(sought, text);
        found(text, &format!("Yes: {text}"));
    }
    found("\n The **lighthouse** ", "the lighthouse");
    not_found(sought, "the lighthouse sells umbrella stands");
    not_found("the light house", "the lighthouse");
    not_found("the lighthouse", "the light house");
}

#[test]
fn letters_that_differ_only_in_case_are_the_same() {
    for (one, other) in [
        ("STRASSE", "straße"),
        ("STRAẞE", "straße"),
        ("STRAẞE", "strasse"),
        ("ΟΔΟΣ", "οδος"),
        ("ΟΔΟΣ", "οδοσ"),
    ] {
        found(one, other);
        found(other, one);
    }
}

#[test]
fn an_accent_is_part_of_its_letter_however_it_is_written() {
    found("caf\u{e9}", "a cafe\u{301}");
    found("cafe\u{301}", "a caf\u{e9}");
    found("caf\u{e9}", "a cafe\u{200d}\u{301}");
    not_found("cafe", "a caf\u{e9}");
}

#[test]
fn a_number_is_not_found_inside_a_longer_one() {
    for text in [
        "costs 340.",
        "3, 340",
        "340",
        "340, 341",
        "a340b",
        "3 . 340",
    ] {
        found("340", text);
    }
    for text in ["1340", "3401", "13402", "1,340", "340.5", "340,5", "3.340"] {
        not_found("340", text);
        not_found("**340**", text);
    }
    found("0.5", "it is 0.5.");
    not_found("0.5", "10.5");
    not_found("0.5", "0.55");
    // Arabic-Indic digits.
    found("\u{663}\u{664}", "\u{663}\u{664}.");
    not_found("\u{663}\u{664}", "\u{661}\u{663}\u{664}");
}

#[test]
fn only_the_end_that_is_a_digit_is_held_against_a_longer_number() {
    found("room 12", "2room 12");
    not_found("room 12", "room 123");
    found("12 rooms", "12 rooms5");
    not_found("12 rooms", "112 rooms");
    found("rooms", "12rooms12");
}

#[test]
fn every_place_is_looked_at_also_where_two_overlap() {
    found("340", "1340 and 340");
    found("1 1", "21 1 1");
    not_found("1 1", "21 12");
}

#[test]
fn a_text_with_nothing_left_cannot_be_looked_for() {
    for text in [
        "",
        "  \n",
        "**",
        "* _ ` ~",
        "\u{200b}",
        "\u{feff}\u{ad}",
        "＊＿",
    ] {
        assert_eq!(Sought::new(text), None, "{text:?}");
    }
    assert!(Sought::new("**.**").is_some());
    not_found("a", "");
}

/// Numbers that look random and are the same each time.
struct Seeded(u64);

impl Seeded {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % limit as u64) as usize
    }

    /// Few pieces, so that one text is often in another. No piece holds a
    /// Greek iota below, which becomes a letter of its own in upper case.
    fn text(&mut self, most: usize) -> String {
        const PIECES: [&str; 24] = [
            "a", "A", "ß", "ẞ", "ss", "ı", "I", "İ", "ﬁ", "ŉ", "ς", "ǆ", "é", "\u{301}", "\u{327}",
            " ", " ", "3", "34", ",", ".", "*", "\u{200d}", "ｋ",
        ];
        (0..=self.below(most))
            .map(|_| PIECES[self.below(PIECES.len())])
            .collect()
    }

    /// The text with one thing changed that nobody should notice.
    fn change(&mut self, text: &str) -> String {
        match self.below(3) {
            0 => text.to_uppercase(),
            1 => text.replace(' ', "  "),
            _ => {
                let words: Vec<&str> = text.split(' ').collect();
                let chosen = self.below(words.len());
                let wrapped = words.iter().enumerate().map(|(at, word)| {
                    if at == chosen && !word.is_empty() {
                        format!("**{word}**")
                    } else {
                        (*word).to_string()
                    }
                });
                wrapped.collect::<Vec<_>>().join(" ")
            }
        }
    }
}

#[test]
fn upper_case_doubled_spaces_and_bold_words_never_change_the_answer() {
    let mut seeded = Seeded(0x5019_0e7e);
    let (mut yes, mut no) = (0, 0);
    for _ in 0..2_000 {
        let (sought, text) = (seeded.text(2), seeded.text(12));
        let answer = appears(&sought, &text);
        match answer {
            Some(true) => yes += 1,
            Some(false) => no += 1,
            None => {}
        }
        let (other_sought, other_text) = (seeded.change(&sought), seeded.change(&text));
        for (sought, text) in [
            (&other_sought, &text),
            (&sought, &other_text),
            (&other_sought, &other_text),
        ] {
            assert_eq!(appears(sought, text), answer, "{sought:?} in {text:?}");
        }
    }
    assert!(yes > 200 && no > 200, "{yes} found and {no} not found");
}

/// Every letter that has a capital, and not only the few above. A new version
/// of Rust or of a crate could part the two.
#[test]
fn every_letter_is_found_in_upper_case() {
    let missed: Vec<char> = ('\0'..=char::MAX)
        .filter(|c| c.to_uppercase().ne([*c]))
        .filter(|c| !c.nfkd().any(|part| part == '\u{345}'))
        .filter(|c| appears(&c.to_string(), &c.to_uppercase().to_string()) != Some(true))
        .collect();
    assert_eq!(missed, Vec::<char>::new());
}
