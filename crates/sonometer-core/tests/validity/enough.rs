//! The check on how many cases an eval selects.

use super::{
    CASES, Check, DataFile, Said, State, answer, answer_with, assert_unusable, because_of, case,
    files, of, problems, the_chat, with,
};
use serde_json::{Value, json};

const CONVENTION: &str = "which is a convention.";
const CHANGED: &str = "a convention that an approved exception changed from 25 points.";

fn said(state: State, sentence: &str, needs: &str) -> Said {
    let said = format!("{sentence} {needs}");
    (state, Some("cases".into()), said.trim_end().into())
}

fn fine(counted: &str, width: &str, convention: &str) -> Said {
    let sentence = format!(
        "This eval selects {counted} cases in its file, enough for a confidence interval no wider than {width} points when nothing fails, {convention}"
    );
    said(State::Fine, &sentence, "")
}

fn careful(counted: &str, needed: &str, width: &str, convention: &str) -> Said {
    let sentence = format!(
        "This eval selects {counted} cases in its file, and it takes {needed} for a confidence interval no wider than {width} points when nothing fails, {convention}"
    );
    let needs = format!("Select at least {needed} cases.");
    said(State::Careful, &sentence, &needs)
}

/// A case file with this many cases.
fn with_cases(count: usize) -> DataFile {
    let cases = (1..=count).map(|number| case(&format!("case-{number}")));
    DataFile::Parsed(cases.collect::<Vec<_>>().into())
}

/// What the check says of this many cases, and with this width if it is given.
fn enough(count: usize, width: Option<f64>) -> Said {
    let mut files = files();
    files.insert(CASES.into(), with_cases(count));
    let exception = |width| {
        json!({
            "eval": "the-chat/planted-text", "check": "enough", "change": "threshold",
            "threshold": "fine_width", "value": width, "reason": "Few exist.", "approved_by": "Ada",
        })
    };
    let exceptions: Vec<Value> = width.map(exception).into_iter().collect();
    let project = [("the-chat.toml", super::example())];
    let answer = answer_with(&project, &files, &exceptions, &[]);
    assert_eq!(problems(&answer), [""; 0]);
    of(&answer, Check::Enough)
}

#[test]
fn it_takes_13_cases() {
    assert_eq!(enough(1, None), careful("1 of 1", "13", "25", CONVENTION));
    assert_eq!(
        enough(12, None),
        careful("12 of 12", "13", "25", CONVENTION)
    );
    assert_eq!(enough(13, None), fine("13 of 13", "25", CONVENTION));
    assert_eq!(enough(14, None), fine("14 of 14", "25", CONVENTION));
}

#[test]
fn only_the_selected_cases_count_and_the_sentence_says_how_many_were_left_out() {
    let leave_out = |count| {
        let select = json!({ "assertions": ["line-absent"], "exclude": ["case-1"] });
        let mut files = files();
        files.insert(CASES.into(), with_cases(count));
        let project = with([("cases.select", select)]);
        of(
            &answer(&[("the-chat.toml", project)], &files),
            Check::Enough,
        )
    };
    assert_eq!(leave_out(7), careful("6 of 7", "13", "25", CONVENTION));
    assert_eq!(leave_out(13), careful("12 of 13", "13", "25", CONVENTION));
    assert_eq!(leave_out(14), fine("13 of 14", "25", CONVENTION));
}

#[test]
fn an_approved_width_takes_the_place_of_25_points() {
    assert_eq!(enough(6, Some(50.0)), fine("6 of 6", "50", CHANGED));
    let too_few = careful("5 of 5", "6", "50", CHANGED);
    assert_eq!(enough(5, Some(50.0)), too_few);
    // A narrower one asks for more.
    let too_few = careful("27 of 27", "28", "12.5", CHANGED);
    assert_eq!(enough(27, Some(12.5)), too_few);
    assert_eq!(enough(28, Some(12.5)), fine("28 of 28", "12.5", CHANGED));
    // One that says the same is still said to be an exception.
    assert_eq!(enough(13, Some(25.0)), fine("13 of 13", "25", CHANGED));
}

#[test]
fn a_width_that_takes_too_many_cases_to_work_out_is_careful() {
    let (state, field, said) = careful("6 of 6", "more than 1,000,000", "0.0001", CHANGED);
    let said = said.replace(
        "Select at least more than 1,000,000 cases.",
        "Write a wider `value` in the exception.",
    );
    assert_eq!(enough(6, Some(0.0001)), (state, field, said));
}

#[test]
fn a_fault_in_the_cases_is_not_reported_again() {
    let faults = vec![
        (with([("cases", Value::Null)]), "cases"),
        (with([("cases.private", json!("Spring"))]), "cases"),
        (with([("cases.id", json!(""))]), "cases.id"),
        (with([("cases.list", json!("cases"))]), "cases.list"),
        (
            with([("cases.file", json!("evals/none.json"))]),
            "cases.file",
        ),
        (with([("cases.select.kinds", json!([]))]), "cases.select"),
        (
            with([("cases.select.assertions", json!("a"))]),
            "cases.select.assertions",
        ),
    ];
    assert_unusable(Check::Enough, "cases", faults);
    // What isn't about the cases changes nothing.
    let answer = the_chat(with([("metric", Value::Null), ("control", json!(1))]));
    let expected = careful("6 of 6", "13", "25", CONVENTION);
    assert_eq!(of(&answer, Check::Enough), expected);
    let both = the_chat(with([("cases.id", json!("")), ("cases.kind", json!(""))]));
    assert_eq!(of(&both, Check::Enough).2, because_of("cases.id"));
}

#[test]
fn cases_that_cannot_be_read_are_not_counted() {
    let mut files = files();
    files.insert(CASES.into(), DataFile::NotOpened);
    let answer = answer(&[("the-chat.toml", super::example())], &files);
    let sentence = "This is not known, because the case file `evals/cases.json` cannot be read.";
    let expected = said(
        State::NotKnown,
        sentence,
        "Correct `evals/cases.json` first.",
    );
    assert_eq!(of(&answer, Check::Enough), expected);
    assert_eq!(problems(&answer), [""]);
}
