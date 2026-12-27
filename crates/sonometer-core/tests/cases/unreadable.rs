//! Files that are there and can't be read.

use super::{ADAPTER, CASES, SET, cases, check, definitions, parsed};
use crate::the_chat::example;
use serde_json::{Value, json};
use sonometer_core::finding::{Check, Finding, State};
use sonometer_core::repository::{Blocked, DataFile, Definitions};

fn problem(path: &str, sentence: &str, needs: &str) -> Finding {
    Finding {
        check: Check::Definition,
        state: State::Problem,
        eval: None,
        case: None,
        file: path.into(),
        field: None,
        sentence: format!("`{path}` {sentence}"),
        needs: Some(needs.into()),
    }
}

fn not_valid(path: &str) -> Finding {
    problem(
        path,
        "is not valid JSON, so nothing in it was checked.",
        "Correct the JSON.",
    )
}

const NOT_JSON: DataFile = DataFile::NotJson { line: None };

/// The example with two evals that name these two files each.
fn two_evals(cases: &str, set: &str) -> Value {
    let mut project = example();
    let mut eval = project["eval"][0].clone();
    eval["cases"]["file"] = json!(cases);
    eval["judge"] = json!({ "validation_set": set });
    let mut other = eval.clone();
    other["slug"] = json!("other");
    project["eval"] = json!([eval, other]);
    project
}

fn place(finding: &Finding) -> (&str, Option<&str>) {
    (&finding.file, finding.field.as_deref())
}

#[test]
fn a_file_that_cannot_be_read_is_one_problem_that_says_why_however_many_evals_use_it() {
    let cannot_open = (
        "cannot be opened, so nothing in it was checked.",
        "Make sure it is a file that you have permission to read.",
    );
    let reasons = [
        (DataFile::Blocked(Blocked::CannotOpen), cannot_open),
        // The caller found it and forgot to read it.
        (DataFile::NotOpened, cannot_open),
        (
            DataFile::Blocked(Blocked::LeadsOutside),
            (
                "is a link that leads outside the repository, so it was not opened.",
                "Replace the link with what it leads to.",
            ),
        ),
        (
            NOT_JSON,
            (
                "is not valid JSON, so nothing in it was checked.",
                "Correct the JSON.",
            ),
        ),
        (
            DataFile::NotJson { line: Some(3) },
            (
                "is not valid JSON on line 3, so nothing in it was checked.",
                "Correct the JSON.",
            ),
        ),
    ];
    let sound = || DataFile::Parsed(cases());
    let entry = json!({ "id": "one", "shown": "Hello.", "verdict": "pass" });
    let sound_set = || DataFile::Parsed(json!([entry]));
    let project = || definitions(two_evals(CASES, SET));
    for (file, (sentence, needs)) in reasons {
        let files = [
            (ADAPTER, DataFile::NotOpened),
            (CASES, file.clone()),
            (SET, sound_set()),
        ];
        assert_eq!(check(project(), files), [problem(CASES, sentence, needs)]);
        let files = [
            (ADAPTER, DataFile::NotOpened),
            (CASES, sound()),
            (SET, file),
        ];
        assert_eq!(check(project(), files), [problem(SET, sentence, needs)]);
    }
    let files = [
        (ADAPTER, DataFile::NotOpened),
        (CASES, sound()),
        (SET, sound_set()),
    ];
    assert_eq!(check(project(), files), []);
}

#[test]
fn a_file_with_two_uses_is_one_problem_when_it_cannot_be_read() {
    let both = definitions(two_evals(CASES, CASES));
    let files = [(ADAPTER, DataFile::NotOpened), (CASES, NOT_JSON)];
    assert_eq!(check(both, files), [not_valid(CASES)]);
}

#[test]
fn an_adapter_only_has_to_be_there_unless_it_is_a_case_file_too() {
    for adapter in [
        DataFile::NotOpened,
        DataFile::Blocked(Blocked::CannotOpen),
        DataFile::Blocked(Blocked::LeadsOutside),
        NOT_JSON,
        DataFile::Parsed(json!(7)),
    ] {
        let files = [(ADAPTER, adapter), (CASES, DataFile::Parsed(cases()))];
        assert_eq!(check(definitions(example()), files), []);
    }
    let mut project = example();
    project["eval"][0]["adapter"] = json!(CASES);
    let with = |file| check(definitions(project.clone()), [(CASES, file)]);
    assert_eq!(with(NOT_JSON), [not_valid(CASES)]);
    assert_eq!(with(DataFile::Parsed(cases())), []);
}

#[test]
fn a_file_that_was_not_found_is_not_also_one_that_cannot_be_read() {
    let findings = check(definitions(example()), [(ADAPTER, DataFile::NotOpened)]);
    let places: Vec<_> = findings.iter().map(place).collect();
    let file = ".sonometer/projects/the-chat.toml";
    assert_eq!(places, [(file, Some("eval.planted-text.cases.file"))]);
}

#[test]
fn files_that_cannot_be_read_come_by_path_between_the_projects_and_the_exceptions() {
    let mut project = two_evals("evals/z.json", "evals/a.json");
    project["eval"][1]["name"] = json!("");
    let root = Definitions {
        exceptions: parsed(json!({ "exception": 3 })),
        ..definitions(project)
    };
    let files = [
        (ADAPTER, DataFile::NotOpened),
        ("evals/a.json", NOT_JSON),
        ("evals/z.json", NOT_JSON),
        // Nobody names this one.
        ("evals/b.json", NOT_JSON),
    ];
    let findings = check(root, files);
    let expected = [
        (".sonometer/projects/the-chat.toml", Some("eval.other.name")),
        ("evals/a.json", None),
        ("evals/z.json", None),
        (".sonometer/exceptions.toml", Some("exception")),
    ];
    assert_eq!(findings.iter().map(place).collect::<Vec<_>>(), expected);
}
