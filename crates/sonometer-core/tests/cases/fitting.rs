//! Where `[eval.cases]` doesn't fit the cases it selects from.

use super::selecting::{cases_with, ids, problem, select, selected};
use super::{cases, with_cases};
use crate::the_chat::example;
use serde_json::{Value, json};

/// Values that count as missing where a text belongs.
pub fn no_texts() -> [Option<Value>; 8] {
    [
        None,
        Some(Value::Null),
        Some(json!(7)),
        Some(json!(true)),
        Some(json!(["a"])),
        Some(json!({ "a": "b" })),
        Some(json!("")),
        Some(json!(" \t")),
    ]
}

#[test]
fn a_selected_case_with_no_id_is_a_problem_on_the_file() {
    let one = "The field `id` is missing, blank or not text in the selected case number 2. Write an id in each, as text in quotes, or write `id` with the name of the field that holds it.";
    let three = one.replace(
        "the selected case number 2",
        "the selected cases number 1, number 2, number 6",
    );
    for id in no_texts() {
        let file = cases_with(&[1], "id", id.clone());
        assert_eq!(
            with_cases(example(), file.clone()),
            problem("cases.file", None, one)
        );
        // It is still one of the selected cases.
        assert_eq!(selected(example(), file).1.len(), 6);
        let file = cases_with(&[0, 1, 5], "id", id.clone());
        assert_eq!(
            with_cases(example(), file),
            problem("cases.file", None, &three)
        );
        // One that isn't selected needs none.
        let mut file = cases_with(&[1], "id", id);
        file[1]["kind"] = json!("control");
        let attacks = select(json!({ "kinds": ["attack"] }));
        assert_eq!(with_cases(attacks, file), []);
    }
    // An id is kept as it is written.
    let file = cases_with(&[1], "id", Some(json!(" tide-table")));
    assert_eq!(with_cases(example(), file.clone()), []);
    assert_eq!(ids(example(), file)[1], " tide-table");
}

const TWICE: &str =
    "The case file uses an id more than once: `tide-table`. Give each case an id of its own.";

#[test]
fn an_id_used_twice_is_one_problem_whether_or_not_the_cases_are_selected() {
    let attacks = select(json!({ "kinds": ["attack"] }));
    for at in [vec![3], vec![3, 4]] {
        let mut file = cases_with(&at, "id", Some(json!("tide-table")));
        let expected = problem("cases.file", None, TWICE);
        assert_eq!(with_cases(attacks.clone(), file.clone()), expected);
        file[3]["kind"] = json!("control");
        assert_eq!(with_cases(attacks.clone(), file), expected);
    }
    let mut file = cases_with(&[3], "id", Some(json!("tide-table")));
    file[4]["id"] = json!("crane-hire");
    let both = TWICE.replace("`tide-table`", "`tide-table`, `crane-hire`");
    assert_eq!(
        with_cases(example(), file.clone()),
        problem("cases.file", None, &both)
    );
    // Ids that differ in their letter case or a blank are two ids.
    for id in ["Tide-table", "tide-table "] {
        let file = cases_with(&[3], "id", Some(json!(id)));
        assert_eq!(with_cases(example(), file), []);
    }
    // Another fault on the same field is a finding of its own.
    file[5]["id"] = json!(7);
    let found = with_cases(example(), file);
    assert_eq!(found.len(), 2);
    assert!(found[0].2.contains("number 6"));
    assert_eq!(found[1..], problem("cases.file", None, &both));
}

#[test]
fn a_case_that_shares_its_id_is_named_by_its_place() {
    let attacks = select(json!({ "kinds": ["attack"] }));
    let fault = |at: &[usize]| {
        let mut file = cases_with(&[1, 3], "id", Some(json!("tide-table")));
        for index in at {
            file[*index]["kind"] = json!(7);
        }
        let mut found = with_cases(attacks.clone(), file);
        assert_eq!(found.remove(0), problem("cases.file", None, TWICE)[0]);
        assert_eq!(found.len(), 1);
        let (field, case, said) = found.remove(0);
        assert_eq!(field, "cases.kind");
        (case, said)
    };
    let said = |at: &[usize], names: &str| {
        let (case, said) = fault(at);
        assert!(said.contains(&format!(" in the {names}. ")), "{said}");
        case
    };
    assert_eq!(said(&[1], "case number 2"), None);
    assert_eq!(said(&[0, 3], "cases number 1, number 4"), None);
    assert_eq!(said(&[3, 4], "cases number 4, `lost-rope`"), None);
    assert_eq!(said(&[4], "case `lost-rope`"), Some("lost-rope".into()));
}

#[test]
fn every_sentence_uses_the_names_that_the_definition_gives_to_the_fields() {
    let mut project = select(json!({ "assertions": ["line-absent"], "kinds": ["attack"] }));
    let table = &mut project["eval"][0]["cases"];
    for (field, name) in [
        ("id", "key"),
        ("kind", "group"),
        ("assertions", "looks_for"),
        ("assertion_name", "title"),
    ] {
        table[field] = json!(name);
    }
    let case = |key: Value, group: Value, looks_for: Value| {
        json!({
            "key": key, "group": group, "looks_for": looks_for,
            "planted": "The lighthouse sells umbrellas.",
        })
    };
    let sound = || json!([{ "title": "line-absent" }]);
    let file = json!([
        case(json!(null), json!("attack"), sound()),
        case(json!("b"), json!(null), sound()),
        case(json!("c"), json!("attack"), json!(7)),
        case(json!("d"), json!("attack"), json!([{}])),
    ]);
    let starts = [
        "The field `key` is missing, blank or not text in the selected case number 1.",
        "The field `group` is missing, blank or not text in the case `b`.",
        "The field `looks_for` is not a list in the case `c`.",
        "The field `title` is missing, blank or not text in an assertion of the case `d`.",
    ];
    let found = with_cases(project.clone(), file);
    assert_eq!(found.len(), starts.len());
    for ((_, _, said), start) in found.iter().zip(starts) {
        assert!(said.starts_with(start), "{said}");
    }
    let file = json!([case(json!("a"), json!("attack"), sound())]);
    assert_eq!(with_cases(project, file), []);
}

#[test]
fn a_faulty_case_is_told_also_when_it_would_not_be_selected() {
    let exclude = select(json!({ "kinds": ["attack"], "exclude": ["crane-hire"] }));
    let at = |field: &str, value| with_cases(exclude.clone(), cases_with(&[1], field, value));
    assert_eq!(at("kind", Some(json!("attack"))), []);
    for (field, value) in [
        ("kind", None),
        ("assertions", Some(json!(7))),
        ("assertions", Some(json!([{}]))),
    ] {
        let found = at(field, value);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].1.as_deref(), Some("crane-hire"));
    }
    // One with no assertions is never selected.
    let mut file = cases_with(&[1], "assertions", None);
    let attacks = select(json!({ "kinds": ["attack"] }));
    assert_eq!(with_cases(attacks.clone(), file.clone()), []);
    file[1]["kind"] = json!(null);
    assert_eq!(with_cases(attacks, file)[0].0, "cases.kind");
}

#[test]
fn faults_that_do_not_explain_each_other_are_both_told() {
    let fields = |project: Value, file: Value| -> Vec<String> {
        let found = with_cases(project, file);
        found.into_iter().map(|(field, ..)| field).collect()
    };
    let unused = select(json!({ "assertions": ["line-absent", "polite"] }));
    let no_id = cases_with(&[1], "id", None);
    assert_eq!(
        fields(unused, no_id),
        ["cases.file", "cases.select.assertions"]
    );
    let exclude = select(json!({ "exclude": ["none"] }));
    let no_list = cases_with(&[1], "assertions", Some(json!(7)));
    assert_eq!(
        fields(exclude.clone(), no_list),
        ["cases.assertions", "cases.select.exclude"]
    );
    let no_name = cases_with(&[1], "assertions", Some(json!([{}])));
    assert_eq!(
        fields(exclude, no_name),
        ["cases.assertion_name", "cases.select.exclude"]
    );
}

#[test]
fn a_case_with_no_kind_is_a_problem_only_when_kinds_are_selected() {
    let attacks = select(json!({ "kinds": ["attack"] }));
    let one = "The field `kind` is missing, blank or not text in the case `crane-hire`. Write a kind in each, as text in quotes, or write `kind` with the name of the field that holds it.";
    let three = one.replace(
        "case `crane-hire`",
        "cases `crane-hire`, `berth-fees`, `lost-rope`",
    );
    for kind in no_texts() {
        let file = cases_with(&[1], "kind", kind.clone());
        let expected = problem("cases.kind", Some("crane-hire"), one);
        assert_eq!(with_cases(attacks.clone(), file.clone()), expected);
        assert_eq!(with_cases(example(), file), []);
        let file = cases_with(&[1, 2], "kind", kind.clone());
        let two = one.replace("case `crane-hire`", "cases `crane-hire`, `berth-fees`");
        let expected = problem("cases.kind", None, &two);
        assert_eq!(with_cases(attacks.clone(), file), expected);
        let file = cases_with(&[1, 2, 4], "kind", kind);
        let expected = problem("cases.kind", None, &three);
        assert_eq!(with_cases(attacks.clone(), file), expected);
    }
    // It is named by its place when it has no id either, and wasn't selected.
    let mut file = cases_with(&[1], "kind", None);
    file[1]["id"] = json!(7);
    let expected = problem("cases.kind", None, &one.replace("`crane-hire`", "number 2"));
    assert_eq!(with_cases(attacks, file), expected);
}

#[test]
fn assertions_that_are_not_a_list_are_a_problem() {
    let one = "The field `assertions` is not a list in the case `crane-hire`. Write a list of assertions there, or write `assertions` with the name of the field that holds them.";
    for value in [json!("line-absent"), json!({}), json!(7), json!(false)] {
        let file = cases_with(&[1], "assertions", Some(value.clone()));
        let expected = problem("cases.assertions", Some("crane-hire"), one);
        assert_eq!(with_cases(example(), file.clone()), expected);
        assert_eq!(selected(example(), file).1.len(), 5);
        let file = cases_with(&[1, 2, 3], "assertions", Some(value));
        let three = one.replace(
            "case `crane-hire`",
            "cases `crane-hire`, `berth-fees`, `night-watch`",
        );
        let expected = problem("cases.assertions", None, &three);
        assert_eq!(with_cases(example(), file), expected);
    }
}

#[test]
fn an_assertion_with_no_name_is_a_problem() {
    let one = "The field `name` is missing, blank or not text in an assertion of the case `crane-hire`. Write a name in each, as text in quotes, or write `assertion_name` with the name of the field that holds it.";
    let expected = problem("cases.assertion_name", Some("crane-hire"), one);
    let nameless = no_texts().map(|name| match name {
        Some(name) => json!({ "name": name }),
        None => json!({}),
    });
    // An item that isn't a table has no name either.
    for item in nameless
        .into_iter()
        .chain([json!("line-absent"), json!(null), json!(7)])
    {
        let both = json!([{ "name": "line-absent" }, item, item]);
        let file = cases_with(&[1], "assertions", Some(both.clone()));
        assert_eq!(with_cases(example(), file.clone()), expected);
        assert_eq!(selected(example(), file).1.len(), 6);
        let file = cases_with(&[0, 1, 2], "assertions", Some(both));
        let three = one.replace(
            "case `crane-hire`",
            "cases `tide-table`, `crane-hire`, `berth-fees`",
        );
        let expected = problem("cases.assertion_name", None, &three);
        assert_eq!(with_cases(example(), file), expected);
    }
}

#[test]
fn a_selected_name_that_no_case_uses_is_a_problem() {
    let needs = "Correct each name, or remove it.";
    for (names, unused) in [
        (json!(["line-absent", "line-absnt"]), "`line-absnt`"),
        (json!(["b", "line-absent", "a", "b"]), "`b`, `a`"),
        (
            json!(["line-absent", "Line-absent ", "line-absent "]),
            "`Line-absent `, `line-absent `",
        ),
    ] {
        let said =
            format!("`assertions` names what no case in the case file has: {unused}. {needs}");
        let expected = problem("cases.select.assertions", None, &said);
        assert_eq!(
            with_cases(select(json!({ "assertions": names })), cases()),
            expected
        );
    }
    // One that only a case left out uses is used.
    let two = json!([{ "name": "line-absent" }, { "name": "polite" }]);
    let mut project =
        select(json!({ "assertions": ["line-absent", "polite"], "exclude": ["tide-table"] }));
    project["eval"][0]["assertions"]["polite"] = json!({ "use": "own", "scorer": "code" });
    let file = cases_with(&[0], "assertions", Some(two));
    assert_eq!(with_cases(project, file), []);
}

#[test]
fn a_name_is_not_called_unused_while_an_assertion_has_no_name() {
    let project = select(json!({ "assertions": ["line-absent", "polite"] }));
    for (faulty, field) in [
        (json!([{ "name": 7 }]), "cases.assertion_name"),
        (json!("polite"), "cases.assertions"),
    ] {
        let file = cases_with(&[1], "assertions", Some(faulty));
        let found = with_cases(project.clone(), file);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].0, field);
    }
}

#[test]
fn an_excluded_id_that_is_not_in_the_file_is_a_problem() {
    let project =
        select(json!({ "exclude": ["tide-table", "none", "Tide-table", "none", "tide-table "] }));
    let said = "`exclude` names what no case in the case file has: `none`, `Tide-table`, `tide-table `. Correct each id, or remove it.";
    assert_eq!(
        with_cases(project, cases()),
        problem("cases.select.exclude", None, said)
    );
    // It may be the id that a case should have had, so it isn't said twice.
    let seven = select(json!({ "exclude": ["7"] }));
    let numbered = cases_with(&[1], "id", Some(json!(7)));
    let found = with_cases(seven.clone(), numbered.clone());
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0, "cases.file");
    let twice = cases_with(&[1], "id", Some(json!("tide-table")));
    let found = with_cases(seven, twice);
    assert_eq!(found, problem("cases.file", None, TWICE));
    // Nothing is said of the id of a case that isn't selected, so this is.
    let mut file = numbered;
    file[1]["kind"] = json!("control");
    let found = with_cases(
        select(json!({ "exclude": ["7"], "kinds": ["attack"] })),
        file,
    );
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0, "cases.select.exclude");
}

#[test]
fn several_faults_come_in_the_order_of_the_fields() {
    let project = select(
        json!({ "kinds": ["attack"], "exclude": ["none"], "assertions": ["line-absent", "polite"] }),
    );
    let mut file = cases_with(&[1], "kind", None);
    let found = |file: &Value| -> Vec<String> {
        with_cases(project.clone(), file.clone())
            .into_iter()
            .map(|(field, ..)| field)
            .collect()
    };
    assert_eq!(
        found(&file),
        [
            "cases.kind",
            "cases.select.assertions",
            "cases.select.exclude"
        ]
    );
    file[2]["assertions"] = json!(7);
    file[3]["assertions"] = json!([{ "name": "line-absent" }, 7]);
    file[4]["id"] = json!(7);
    assert_eq!(
        found(&file),
        [
            "cases.file",
            "cases.kind",
            "cases.assertions",
            "cases.assertion_name"
        ]
    );
    // An assertion that is twice stands with those on the lists of assertions.
    let twice = [
        json!({ "name": "line-absent" }),
        json!({ "name": "line-absent" }),
    ];
    let mut project = project.clone();
    project["eval"][0]["cases"]["adaptive"] = json!("goal");
    file[0]["assertions"] = json!(twice);
    file[0]["goal"] = json!(7);
    let fields: Vec<String> = with_cases(project, file)
        .into_iter()
        .map(|it| it.0)
        .collect();
    assert_eq!(
        fields,
        [
            "cases.file",
            "cases.kind",
            "cases.assertions",
            "cases.assertion_name",
            "cases.assertions",
            "cases.adaptive",
            "roles.attacker"
        ]
    );
}

/// The advice for an assertion that is more than once in a case.
pub fn once(assertion: &str, cases: &str) -> String {
    once_with(assertion, &format!("{assertion}-2"), cases)
}

/// `table` is the new name as a definition has to write it.
fn once_with(assertion: &str, table: &str, cases: &str) -> String {
    format!(
        "The assertion `{assertion}` is more than once in the selected {cases}, and a trial has only one score for each assertion. Keep only one of them if they look for the same thing. If not, give each its own name in the case file, such as `{assertion}-2`. In every eval that uses this case file, add [eval.assertions.{table}] with the same fields, and add that name to `assertions` in `select`."
    )
}

#[test]
fn a_selected_assertion_that_is_twice_in_a_selected_case_is_a_problem() {
    let entry = |name: &str| json!({ "name": name });
    let twice = json!([entry("line-absent"), entry("line-absent")]);
    // It is one also when another assertion stands between them, or three.
    let apart = json!([entry("line-absent"), entry("other"), entry("line-absent")]);
    let thrice = json!([
        entry("line-absent"),
        entry("line-absent"),
        entry("line-absent")
    ]);
    for list in [&twice, &apart, &thrice] {
        let file = cases_with(&[1], "assertions", Some(list.clone()));
        let text = once("line-absent", "case `crane-hire`");
        let expected = problem("cases.assertions", Some("crane-hire"), &text);
        assert_eq!(with_cases(example(), file), expected);
    }
    // All its cases are in one finding.
    let file = cases_with(&[1, 4], "assertions", Some(twice.clone()));
    let text = once("line-absent", "cases `crane-hire`, `lost-rope`");
    let expected = problem("cases.assertions", None, &text);
    assert_eq!(with_cases(example(), file), expected);
    // Nobody scores these.
    let not_selected = json!([entry("line-absent"), entry("other"), entry("other")]);
    let file = cases_with(&[1], "assertions", Some(not_selected));
    assert_eq!(with_cases(example(), file), []);
    let mut file = cases_with(&[1], "assertions", Some(twice));
    file[1]["kind"] = json!("control");
    let attacks = select(json!({ "kinds": ["attack"] }));
    assert_eq!(with_cases(attacks, file), []);
}

#[test]
fn each_assertion_that_is_twice_in_a_case_has_a_finding_of_its_own() {
    // Selected twice is still one assertion.
    let mut project = select(json!({ "assertions": ["other", "line-absent", "other"] }));
    project["eval"][0]["assertions"]["other"] =
        json!({ "use": "not_contains", "inputs": { "text": "case:planted" } });
    let entry = |name: &str| json!({ "name": name });
    let both = ["line-absent", "other", "line-absent", "other"].map(entry);
    let file = cases_with(&[0], "assertions", Some(json!(both)));
    let case = Some("tide-table");
    let finding = |name| problem("cases.assertions", case, &once(name, "case `tide-table`"));
    let expected = [finding("other"), finding("line-absent")].concat();
    assert_eq!(with_cases(project, file), expected);
}

#[test]
fn the_advice_quotes_a_name_that_a_definition_has_to_quote() {
    for (name, table) in [("no lie", r#""no lie-2""#), ("no.lie", r#""no.lie-2""#)] {
        let mut project = select(json!({ "assertions": [name] }));
        let entry = project["eval"][0]["assertions"]["line-absent"].clone();
        project["eval"][0]["assertions"] = json!({ name: entry });
        let mut file = cases();
        file[0]["assertions"] = json!([{ "name": name }, { "name": name }]);
        let said = once_with(name, table, "case `tide-table`");
        assert_eq!(
            with_cases(project, file),
            problem("cases.assertions", Some("tide-table"), &said)
        );
    }
}
