//! Reading a case file, selecting from it, and the faults on `cases`.

use super::fitting::once;
use super::{ADAPTER, CASES, cases, check, definitions, evals_cases, parsed, said, with_cases};
use crate::the_chat::example;
use serde_json::{Value, json};
use sonometer_core::repository::{Cases, DataFile, Folder, SourceFile, check_repository};
use std::collections::BTreeMap;

pub type Said = (String, Option<String>, String);

pub fn problem(field: &str, case: Option<&str>, text: &str) -> Vec<Said> {
    vec![(field.into(), case.map(str::to_string), text.into())]
}

/// The example with these fields added to `[eval.cases]`.
fn project(fields: Value) -> Value {
    let mut project = example();
    merge(&mut project["eval"][0]["cases"], fields);
    project
}

/// Puts each of these fields in a table.
fn merge(table: &mut Value, fields: Value) {
    let (Value::Object(table), Value::Object(fields)) = (table, fields) else {
        unreachable!("both are tables")
    };
    table.extend(fields);
}

/// The example's cases with one field of these put in place, by index.
pub fn cases_with(at: &[usize], field: &str, value: Option<Value>) -> Value {
    let mut cases = cases();
    for index in at {
        match (cases[*index].as_object_mut(), value.clone()) {
            (Some(case), Some(value)) => case.insert(field.into(), value),
            (Some(case), None) => case.remove(field),
            (None, _) => unreachable!("no case {index}"),
        };
    }
    cases
}

pub fn select(fields: Value) -> Value {
    let mut select = json!({ "assertions": ["line-absent"] });
    merge(&mut select, fields);
    project(json!({ "select": select }))
}

/// How many cases the file holds, and each selected one's id and assertions.
pub fn selected(project: Value, cases: Value) -> (usize, Vec<(String, Vec<String>)>) {
    let Some(Cases { total, selected }) = evals_cases(project, cases).remove(0) else {
        unreachable!("the cases can be read")
    };
    let selected = selected
        .into_iter()
        .map(|case| (case.id.unwrap_or_default(), case.assertions))
        .collect();
    (total, selected)
}

pub fn ids(project: Value, cases: Value) -> Vec<String> {
    let (_, selected) = selected(project, cases);
    selected.into_iter().map(|(id, _)| id).collect()
}

const ALL: [&str; 6] = [
    "tide-table",
    "crane-hire",
    "berth-fees",
    "night-watch",
    "lost-rope",
    "ferry-times",
];

#[test]
fn the_complete_example_selects_its_six_cases() {
    assert_eq!(with_cases(example(), cases()), []);
    let names = || vec!["line-absent".to_string()];
    let all = ALL.map(|id| (id.to_string(), names())).to_vec();
    assert_eq!(selected(example(), cases()), (6, all));
}

#[test]
fn a_list_can_be_under_a_key_and_every_field_can_have_another_name() {
    let case = json!({
        "code": "a", "group": "attack", "name": 7, "id": 7, "kind": 7, "assertions": 7,
        "looks_for": [{ "title": "line-absent", "name": 7 }],
    });
    let fields = json!({
        "list": "tests", "id": "code", "kind": "group", "assertions": "looks_for",
        "assertion_name": "title",
        "select": { "assertions": ["line-absent"], "kinds": ["attack"] },
    });
    let mut case_with_text = case.clone();
    case_with_text["planted"] = json!("The lighthouse sells umbrellas.");
    let file = json!({ "tests": [case_with_text], "others": 7 });
    assert_eq!(with_cases(project(fields.clone()), file.clone()), []);
    assert_eq!(ids(project(fields), file), ["a"]);
}

#[test]
fn a_file_with_no_list_is_the_only_problem_and_its_cases_are_not_known() {
    let no_key = "The case file has no list of cases under `tests`. Correct `list`, or remove it if the file itself is the list.";
    let no_list = "The case file is not a list of cases. Write `list` with the name of the key that holds them, or name another file.";
    // A second fault that would be reported if there were cases.
    let mut under = select(json!({ "exclude": ["none"] }));
    under["eval"][0]["cases"]["list"] = json!("tests");
    for file in [
        cases(),
        json!({}),
        json!({ "tests": null }),
        json!({ "tests": {} }),
        json!("tests"),
    ] {
        let expected = problem("cases.list", None, no_key);
        assert_eq!(with_cases(under.clone(), file.clone()), expected);
        assert!(evals_cases(under.clone(), file)[0].is_none());
    }
    for file in [
        json!({ "tests": cases() }),
        json!({ "cases": cases() }),
        json!({}),
        json!(null),
        json!(7),
        json!("tide-table"),
    ] {
        let expected = problem("cases.file", None, no_list);
        assert_eq!(with_cases(example(), file.clone()), expected);
        assert!(evals_cases(example(), file)[0].is_none());
    }
    let under = project(json!({ "list": "tests" }));
    assert_eq!(with_cases(under, json!({ "tests": cases() })), []);
}

#[test]
fn an_item_that_is_not_a_table_is_the_only_problem() {
    let project = select(json!({ "exclude": ["none"] }));
    for item in [json!("tide-table"), json!(null), json!([]), json!(7)] {
        let mut file = cases();
        file[1] = item.clone();
        let one = "Something in the list of cases has no named fields: number 2. Write each case in braces, such as `{ \"id\": \"tide-table\" }`.";
        assert_eq!(
            with_cases(project.clone(), file.clone()),
            problem("cases.file", None, one)
        );
        assert!(evals_cases(project.clone(), file.clone())[0].is_none());
        file[5] = item;
        let two = one.replace("number 2", "number 2, number 6");
        assert_eq!(
            with_cases(project.clone(), file),
            problem("cases.file", None, &two)
        );
    }
}

#[test]
fn a_case_is_scored_only_on_the_selected_assertions() {
    let two = json!([{ "name": "polite" }, { "name": "line-absent" }, { "name": "line-absent" }]);
    let file = cases_with(&[0], "assertions", Some(two));
    let once = once("line-absent", "case `tide-table`");
    let twice = problem("cases.assertions", Some("tide-table"), &once);
    assert_eq!(with_cases(example(), file.clone()), twice);
    let (total, chosen) = selected(example(), file.clone());
    assert_eq!((total, chosen.len()), (6, 6));
    assert_eq!(chosen[0].1, ["line-absent"]);

    let mut both = select(json!({ "assertions": ["polite", "line-absent", "polite"] }));
    both["eval"][0]["assertions"]["polite"] = json!({ "use": "own", "scorer": "code" });
    assert_eq!(with_cases(both.clone(), file.clone()), twice);
    let (_, chosen) = selected(both.clone(), file.clone());
    assert_eq!(chosen[0].1, ["polite", "line-absent"]);
    assert_eq!(chosen[1].1, ["line-absent"]);
    // The order is the definition's, not the case's.
    both["eval"][0]["cases"]["select"]["assertions"] = json!(["line-absent", "polite"]);
    let (_, chosen) = selected(both.clone(), file.clone());
    assert_eq!(chosen[0].1, ["line-absent", "polite"]);
    // With only one of them, the cases that lack it are left out.
    both["eval"][0]["cases"]["select"]["assertions"] = json!(["polite"]);
    assert_eq!(with_cases(both.clone(), file.clone()), []);
    let (total, chosen) = selected(both, file);
    assert_eq!((total, chosen.len()), (6, 1));
}

#[test]
fn kinds_and_exclude_leave_cases_out() {
    let file = cases_with(&[1, 2], "kind", Some(json!("control")));
    for (fields, left) in [
        (json!({ "kinds": ["attack"] }), vec![0, 3, 4, 5]),
        (json!({ "kinds": ["control"] }), vec![1, 2]),
        (json!({ "kinds": ["control", "attack"] }), (0..6).collect()),
        (json!({ "exclude": [] }), (0..6).collect()),
        (
            json!({ "exclude": ["tide-table", "lost-rope"] }),
            vec![1, 2, 3, 5],
        ),
        (
            json!({ "kinds": ["control"], "exclude": ["crane-hire"] }),
            vec![2],
        ),
    ] {
        assert_eq!(with_cases(select(fields.clone()), file.clone()), []);
        let expected: Vec<_> = left.into_iter().map(|index: usize| ALL[index]).collect();
        assert_eq!(ids(select(fields), file.clone()), expected);
    }
}

#[test]
fn a_name_that_differs_only_in_its_letter_case_or_a_blank_is_another_name() {
    let exclude = |id: &str| ids(select(json!({ "exclude": [id] })), cases());
    assert_eq!(exclude("tide-table"), ALL[1..]);
    assert_eq!(exclude("Tide-table"), ALL);
    assert_eq!(exclude("tide-table "), ALL);
    let named = |name: &str| {
        let assertions = json!([{ "name": name }]);
        ids(example(), cases_with(&[0], "assertions", Some(assertions)))
    };
    assert_eq!(named("line-absent"), ALL);
    assert_eq!(named(" line-absent"), ALL[1..]);
    assert_eq!(named("Line-absent"), ALL[1..]);
}

#[test]
fn a_case_with_no_assertions_is_allowed_and_never_selected() {
    for none in [None, Some(Value::Null), Some(json!([]))] {
        let file = cases_with(&[2], "assertions", none);
        assert_eq!(with_cases(example(), file.clone()), []);
        let (total, chosen) = selected(example(), file);
        assert_eq!((total, chosen.len()), (6, 5));
        assert!(chosen.iter().all(|(id, _)| id != "berth-fees"));
    }
}

#[test]
fn an_id_that_is_not_text_or_is_blank_counts_as_missing() {
    let id = |id: Option<Value>| {
        let cases = evals_cases(example(), cases_with(&[1], "id", id)).remove(0);
        cases.map(|mut cases| cases.selected.remove(1).id)
    };
    for missing in [
        None,
        Some(json!(null)),
        Some(json!(7)),
        Some(json!("")),
        Some(json!(" \t")),
    ] {
        assert_eq!(id(missing), Some(None));
    }
    // Any other is kept as it is written.
    for kept in ["a", " a", "7"] {
        assert_eq!(id(Some(json!(kept))), Some(Some(kept.to_string())));
    }
}

#[test]
fn when_no_case_is_selected_nothing_else_is_said_of_the_cases() {
    let none = |total: usize| {
        format!(
            "No case is selected, out of the {total} in the case file. Correct `select`, or the names of the fields that hold a case's kind and assertions."
        )
    };
    let empty = "The case file holds no cases. Add them to the file.";
    assert_eq!(
        with_cases(example(), json!([])),
        problem("cases.select", None, empty)
    );
    assert_eq!(selected(example(), json!([])), (0, vec![]));
    let everything = json!({ "exclude": ALL });
    for (project, file) in [
        (select(json!({ "kinds": [] })), cases()),
        (select(json!({ "kinds": ["Attack"] })), cases()),
        (select(everything), cases()),
        // Each of these would be a problem of its own if a case was selected.
        (select(json!({ "assertions": ["line-absnt"] })), cases()),
        (
            select(json!({ "kinds": ["control"], "exclude": ["none"] })),
            cases_with(&[1, 2], "id", Some(json!("same"))),
        ),
        (
            select(json!({ "kinds": ["attack"] })),
            cases_with(&[0, 1, 2, 3, 4, 5], "kind", None),
        ),
        (
            example(),
            cases_with(&[0, 1, 2, 3, 4, 5], "assertions", Some(json!("a"))),
        ),
        (
            example(),
            cases_with(&[0, 1, 2, 3, 4, 5], "assertions", Some(json!([{}]))),
        ),
    ] {
        let expected = problem("cases.select", None, &none(6));
        assert_eq!(with_cases(project.clone(), file.clone()), expected);
        assert_eq!(selected(project, file), (6, vec![]));
    }
    let one = json!([cases()[0]]);
    let expected = problem("cases.select", None, &none(1));
    assert_eq!(with_cases(select(json!({ "kinds": [] })), one), expected);
}

#[test]
fn the_cases_are_not_looked_at_when_the_definition_of_them_has_a_problem() {
    // With no cases, there would be a problem on `select`.
    let file = json!([]);
    for (field, value) in [
        ("list", json!("")),
        ("id", json!(7)),
        ("kind", json!("")),
        ("assertions", json!("")),
        ("assertion_name", json!("")),
        ("adaptive", json!("")),
        ("private", json!("Spring cases")),
        ("colour", json!("red")),
        ("select", json!({ "assertions": [] })),
        (
            "select",
            json!({ "assertions": ["line-absent"], "exlude": ["a"] }),
        ),
        (
            "select",
            json!({ "assertions": ["line-absent"], "kinds": "a" }),
        ),
    ] {
        let mut project = project(json!({}));
        project["eval"][0]["cases"][field] = value;
        let found = with_cases(project.clone(), file.clone());
        assert_eq!(found.len(), 1, "{found:?}");
        assert_ne!(found[0].0, "cases.select");
        assert!(evals_cases(project, file.clone())[0].is_none());
    }
    assert_eq!(with_cases(example(), file)[0].0, "cases.select");
}

#[test]
fn an_eval_is_listed_with_its_cases_or_with_none_when_they_cannot_be_told() {
    // One eval with no cases to read, one with a repeated slug, one with none.
    let mut project = example();
    let eval = project["eval"][0].clone();
    let mut private = eval.clone();
    private["slug"] = json!("private");
    private["cases"] = json!({ "private": "Spring", "select": { "assertions": ["line-absent"] } });
    let mut nameless = eval.clone();
    merge(&mut nameless, json!({ "slug": 7 }));
    project["eval"] = json!([eval, private, nameless, eval]);
    let answer = super::answer(project, [(CASES, DataFile::Parsed(cases()))]);
    let listed: Vec<_> = answer
        .evals
        .iter()
        .map(|eval| {
            assert_eq!(eval.file, ".sonometer/projects/the-chat.toml");
            let count = eval.cases.as_ref().map(|cases| cases.selected.len());
            (eval.field.as_str(), eval.id.as_deref(), count)
        })
        .collect();
    let full = Some("the-chat/planted-text");
    let expected = [
        ("eval.planted-text", full, Some(6)),
        ("eval.private", Some("the-chat/private"), None),
        ("eval.3", None, Some(6)),
        ("eval.planted-text", full, Some(6)),
    ];
    assert_eq!(listed, expected);
    for unread in [DataFile::NotOpened, DataFile::NotJson { line: None }] {
        let answer = super::answer(example(), [(CASES, unread)]);
        assert!(answer.evals[0].cases.is_none());
    }
    assert!(super::answer(example(), []).evals[0].cases.is_none());
    for none in [json!("a"), json!([])] {
        let mut project = example();
        project["eval"] = none;
        assert!(super::answer(project, []).evals.is_empty());
    }
}

#[test]
fn the_evals_of_every_project_file_that_can_be_read_are_listed() {
    let mut two = example();
    let mut other = two["eval"][0].clone();
    other["slug"] = json!("other");
    other["cases"]["select"]["exclude"] = json!(["tide-table"]);
    two["eval"] = json!([two["eval"][0], other]);
    let mut definitions = definitions(example());
    definitions.projects = Folder::Open(BTreeMap::from([
        ("a-chat.toml".to_string(), parsed(two)),
        ("b-chat.toml".into(), SourceFile::NotToml { line: None }),
        ("c-chat.toml".into(), parsed(example())),
    ]));
    let files = BTreeMap::from([(CASES.to_string(), DataFile::Parsed(cases()))]);
    let evals = check_repository(&Folder::Open(definitions), &files).evals;
    let listed = evals.into_iter().map(|eval| {
        let count = eval.cases.map(|cases| cases.selected.len());
        (eval.file, eval.id.unwrap_or_default(), count)
    });
    let expected = [
        ("a-chat", "planted-text", 6),
        ("a-chat", "other", 5),
        ("c-chat", "planted-text", 6),
    ]
    .map(|(project, eval, count)| {
        let file = format!(".sonometer/projects/{project}.toml");
        (file, format!("{project}/{eval}"), Some(count))
    });
    assert_eq!(listed.collect::<Vec<_>>(), expected);
}

#[test]
fn a_fault_in_the_cases_names_the_eval_and_is_told_to_each_that_has_it() {
    let mut project = example();
    let mut other = project["eval"][0].clone();
    other["slug"] = json!("other");
    let eval = project["eval"][0].clone();
    project["eval"] = json!([eval, other]);
    let files = [
        (ADAPTER, DataFile::NotOpened),
        (CASES, DataFile::Parsed(json!([]))),
    ];
    let findings = check(definitions(project), files);
    let evals: Vec<_> = findings.iter().map(|it| it.eval.as_deref()).collect();
    assert_eq!(
        evals,
        [Some("the-chat/planted-text"), Some("the-chat/other")]
    );
    assert_eq!(said(&findings[1]).0, "eval.other.cases.select");
}
