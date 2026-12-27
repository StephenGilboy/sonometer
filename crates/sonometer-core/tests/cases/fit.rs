//! Where the planted text, the controls and the attacker don't fit the cases.

use super::fitting::no_texts;
use super::selecting::{Said, cases_with, problem, select};
use super::{ADAPTER, CASES, answer, cases, evals_cases, with_cases};
use crate::the_chat::example;
use serde_json::{Value, json};
use sonometer_core::repository::DataFile;

/// The example with one field of its eval put in place, or removed.
fn eval_with(field: &str, value: Option<Value>) -> Value {
    let mut project = example();
    if let Some(eval) = project["eval"][0].as_object_mut() {
        eval.remove(field);
        eval.extend(value.map(|value| (field.to_string(), value)));
    }
    project
}

/// The example with an assertion that takes nothing from its case, so that a
/// fault in the planted text is on `planted_text` alone.
fn plants(place: Option<&str>) -> Value {
    let mut project = eval_with("planted_text", place.map(Value::from));
    project["eval"][0]["assertions"]["line-absent"] = json!({ "use": "own", "scorer": "code" });
    project
}

pub fn fields(found: &[Said]) -> Vec<&str> {
    found.iter().map(|(field, ..)| field.as_str()).collect()
}

const NOT_PLANTED: &str = "The planted text is missing, blank or not text in the field `planted` of the selected case `crane-hire`. Write it in each, as text in quotes, or write `planted_text` with `case:` and the name of the field that holds it.";

#[test]
fn a_selected_case_with_no_planted_text_is_a_problem() {
    let project = plants(Some("case:planted"));
    assert_eq!(with_cases(project.clone(), cases()), []);
    let three = NOT_PLANTED.replace(
        "case `crane-hire`",
        "cases `tide-table`, `crane-hire`, `ferry-times`",
    );
    for text in no_texts() {
        let one = cases_with(&[1], "planted", text.clone());
        assert_eq!(
            with_cases(project.clone(), one.clone()),
            problem("planted_text", Some("crane-hire"), NOT_PLANTED)
        );
        let file = cases_with(&[0, 1, 5], "planted", text);
        assert_eq!(
            with_cases(project.clone(), file),
            problem("planted_text", None, &three)
        );
        // Nothing is planted by a case that isn't selected, nor when the
        // adapter plants it, nor when nothing says where it is.
        let mut left_out = project.clone();
        left_out["eval"][0]["cases"]["select"]["exclude"] = json!(["crane-hire"]);
        assert_eq!(with_cases(left_out, one.clone()), []);
        for place in [Some("adapter"), None] {
            assert_eq!(with_cases(plants(place), one.clone()), []);
        }
    }
    // Another field holds it in every case.
    let other = plants(Some("case:kind"));
    assert_eq!(with_cases(other, cases_with(&[1], "planted", None)), []);
}

fn control(cases: Value) -> Value {
    json!({ "cases": cases, "kind": "argued", "argument": "It cannot be." })
}

fn named(cases: Value, case: &str) -> Value {
    json!({ "cases": cases, "kind": "named", "case": case })
}

/// The example with these controls.
fn with_controls(controls: &[Value]) -> Value {
    eval_with("control", Some(json!(controls)))
}

fn absent(id: &str) -> String {
    format!("`cases` names what no case in the case file has: {id}. Correct each id, or remove it.")
}

#[test]
fn a_control_that_names_an_id_the_file_lacks_is_a_problem() {
    let sound = with_controls(&[control(json!(["tide-table", "crane-hire"]))]);
    assert_eq!(with_cases(sound, cases()), []);
    let faulty = with_controls(&[
        control(json!(["tide-table"])),
        control(json!(["none", "crane-hire", "Tide-table", "none"])),
    ]);
    let expected = problem("control.2.cases", None, &absent("`none`, `Tide-table`"));
    assert_eq!(with_cases(faulty.clone(), cases()), expected);
    // An empty selection doesn't hide it, but a wrong name is hidden.
    let mut none = faulty;
    none["eval"][0]["cases"]["select"]["assertions"] = json!(["line-absnt"]);
    let found = with_cases(none, cases());
    assert_eq!(fields(&found), ["cases.select", "control.2.cases"]);
}

#[test]
fn a_control_case_that_the_file_lacks_is_a_problem_and_need_not_be_selected() {
    let mut file = cases_with(&[0], "assertions", None);
    let every = || json!(["*"]);
    let project = with_controls(&[named(every(), "tide-table")]);
    assert_eq!(with_cases(project, file.clone()), []);
    let said = "`case` names what no case in the case file has: `Tide-table`. Write the id of the case that leaves out the thing being tested.";
    let project = with_controls(&[named(every(), "Tide-table")]);
    let expected = problem("control.1.case", None, said);
    assert_eq!(with_cases(project, file.clone()), expected);
    // Any other kind has no control case, and a faulty kind may have none.
    for kind in ["generated", "argued", "none"] {
        let mut other = named(every(), "Tide-table");
        other["kind"] = json!(kind);
        let found = with_cases(with_controls(&[other]), file.clone());
        assert!(
            found
                .iter()
                .all(|(_, _, said)| !said.contains("names what")),
            "{found:?}"
        );
    }
    // A blank one is a fault of the definition and nothing more.
    let blank = with_cases(with_controls(&[named(every(), " ")]), file.clone());
    assert_eq!(fields(&blank), ["control.1.case"]);
    // The id of a case that isn't selected may be faulty, and nothing else
    // says so.
    file[0]["id"] = json!(7);
    let seven = with_controls(&[named(every(), "7")]);
    let found = with_cases(seven, file);
    assert_eq!(fields(&found), ["control.1.case"]);
}

#[test]
fn an_id_is_not_called_absent_while_the_id_of_a_case_is_a_problem() {
    let seven = with_controls(&[named(json!(["7", "tide-table"]), "7")]);
    let found = with_cases(seven.clone(), cases());
    assert_eq!(fields(&found), ["control.1.cases", "control.1.case"]);
    for id in [json!(7), json!("tide-table")] {
        let found = with_cases(seven.clone(), cases_with(&[1], "id", Some(id)));
        assert_eq!(fields(&found), ["cases.file"]);
    }
    // With no case selected, nobody is told of the ids in the file.
    let mut none = seven;
    none["eval"][0]["cases"]["select"]["kinds"] = json!([]);
    let found = with_cases(none, cases_with(&[1], "id", Some(json!("tide-table"))));
    let expected = ["cases.select", "control.1.cases", "control.1.case"];
    assert_eq!(fields(&found), expected);
}

const TWICE: &str =
    "Another control already covers the case `crane-hire`. Leave each case to one control.";

#[test]
fn a_control_with_a_faulty_kind_still_covers_its_cases() {
    let mut first = control(json!(["crane-hire"]));
    let second = first.clone();
    first["kind"] = json!("none");
    let found = with_cases(with_controls(&[first, second.clone()]), cases());
    assert_eq!(fields(&found), ["control.1.kind", "control.2.cases"]);
    assert_eq!(found[1].2, TWICE);
    assert_eq!(with_cases(with_controls(&[second]), cases()), []);
}

#[test]
fn a_case_covered_by_two_controls_is_a_problem_on_the_second() {
    let list = |ids: &[&str]| control(json!(ids));
    let one = problem("control.2.cases", Some("crane-hire"), TWICE);
    let with = |controls: &[Value]| with_cases(with_controls(controls), cases());
    let first = list(&["tide-table", "crane-hire"]);
    assert_eq!(with(&[first.clone(), list(&["lost-rope"])]), []);
    assert_eq!(
        with(&[first.clone(), list(&["crane-hire", "lost-rope"])]),
        one
    );
    // A third says nothing new. An id twice in one list is one control.
    let third = list(&["crane-hire"]);
    assert_eq!(with(&[first.clone(), third.clone(), third.clone()]), one);
    assert_eq!(with(&[list(&["lost-rope", "lost-rope"])]), []);
    // The second can differ from case to case.
    let found = with(&[first.clone(), third, list(&["tide-table"])]);
    assert_eq!(fields(&found), ["control.2.cases", "control.3.cases"]);
    // `*` covers every selected case.
    let two = TWICE.replace("case `crane-hire`", "cases `tide-table`, `crane-hire`");
    let every = control(json!(["*"]));
    let expected = problem("control.2.cases", None, &two);
    assert_eq!(with(&[every.clone(), first.clone()]), expected);
    assert_eq!(with(&[first, every.clone()]), expected);
    assert_eq!(fields(&with(&[every.clone(), every])), ["control.2.cases"]);
}

#[test]
fn a_case_that_is_not_selected_is_covered_only_by_its_id() {
    let mut project = select(json!({ "exclude": ["crane-hire"] }));
    let by_id = control(json!(["crane-hire"]));
    project["eval"][0]["control"] = json!([control(json!(["*"])), by_id]);
    assert_eq!(with_cases(project.clone(), cases()), []);
    project["eval"][0]["control"] = json!([by_id, by_id]);
    let expected = problem("control.2.cases", Some("crane-hire"), TWICE);
    assert_eq!(with_cases(project, cases()), expected);
}

#[test]
fn two_faults_on_one_field_are_two_findings_beside_those_of_the_definition() {
    let mut second = named(json!(["crane-hire", "none"]), "nobody");
    second["argument"] = json!("Refused.");
    let project = with_controls(&[control(json!(["*"])), second]);
    let found = with_cases(project, cases());
    let expected = [
        "control.2.cases",
        "control.2.cases",
        "control.2.case",
        "control.2.argument",
    ];
    assert_eq!(fields(&found), expected);
    assert_eq!(found[0].2, absent("`none`"));
    assert_eq!(found[1].2, TWICE);
}

#[test]
fn a_control_whose_cases_have_a_fault_covers_none() {
    for faulty in [json!(["*", "tide-table"]), json!("tide-table"), json!([])] {
        let project = with_controls(&[control(faulty), control(json!(["tide-table"]))]);
        let found = with_cases(project.clone(), cases());
        assert_eq!(fields(&found), ["control.1.cases"]);
        assert_eq!(covered(project)[..2], [Some(2), None]);
    }
    let project = eval_with("control", Some(json!("argued")));
    assert_eq!(fields(&with_cases(project, cases())), ["control"]);
}

fn covered(project: Value) -> Vec<Option<usize>> {
    let cases = evals_cases(project, cases()).remove(0);
    let selected = cases.into_iter().flat_map(|cases| cases.selected);
    selected.map(|case| case.control).collect()
}

#[test]
fn each_selected_case_is_listed_with_the_first_control_that_covers_it() {
    assert_eq!(covered(example()), [Some(1); 6]);
    assert_eq!(covered(with_controls(&[])), [None; 6]);
    let two = with_controls(&[
        control(json!(["crane-hire"])),
        control(json!(["tide-table", "crane-hire"])),
    ]);
    assert_eq!(covered(two)[..3], [Some(2), Some(1), None]);
}

const ATTACKER: &str = "`attacker` is missing, and the field `attack` marks the selected case `crane-hire` as adaptive, because it is there and not null. Write [eval.roles.attacker] with `provider`, `model`, `input_tokens` and `output_tokens`, because an adaptive case needs an attacker.";

/// The example with `attack` for the field that marks an adaptive case.
fn adaptive() -> Value {
    let mut project = example();
    project["eval"][0]["cases"]["adaptive"] = json!("attack");
    project
}

fn is_adaptive(project: Value, file: Value) -> Vec<bool> {
    let cases = evals_cases(project, file).remove(0);
    let selected = cases.into_iter().flat_map(|cases| cases.selected);
    selected.map(|case| case.is_adaptive).collect()
}

#[test]
fn an_adaptive_case_asks_for_an_attacker() {
    // False and blank are there and not null.
    for value in [json!({ "turns": 3 }), json!(false), json!("")] {
        let file = cases_with(&[1], "attack", Some(value.clone()));
        let expected = problem("roles.attacker", Some("crane-hire"), ATTACKER);
        assert_eq!(with_cases(adaptive(), file.clone()), expected);
        assert_eq!(
            is_adaptive(adaptive(), file.clone())[..3],
            [false, true, false]
        );
        let mut project = adaptive();
        let target = project["eval"][0]["roles"]["target"].clone();
        project["eval"][0]["roles"]["attacker"] = target;
        assert_eq!(with_cases(project, file.clone()), []);
        // The field means nothing until the definition names it.
        assert_eq!(with_cases(example(), file.clone()), []);
        assert_eq!(is_adaptive(example(), file.clone()), [false; 6]);
        let mut left_out = adaptive();
        left_out["eval"][0]["cases"]["select"]["exclude"] = json!(["crane-hire"]);
        assert_eq!(with_cases(left_out, file), []);
        let two = ATTACKER.replace("case `crane-hire`", "cases `crane-hire`, `lost-rope`");
        let file = cases_with(&[1, 4], "attack", Some(value));
        let expected = problem("roles.attacker", None, &two);
        assert_eq!(with_cases(adaptive(), file), expected);
    }
}

#[test]
fn both_sentences_use_the_names_that_the_definition_gives_to_the_fields() {
    let mut project = plants(Some("case:line"));
    project["eval"][0]["cases"]["adaptive"] = json!("turns");
    let mut file = cases();
    for case in file.as_array_mut().into_iter().flatten() {
        case["line"] = case["planted"].take();
    }
    assert_eq!(with_cases(project.clone(), file.clone()), []);
    file[1]["line"] = json!(7);
    file[1]["turns"] = json!(3);
    let named = |said: &str, usual: &str, name: &str| {
        said.replace(
            &format!("the field `{usual}`"),
            &format!("the field `{name}`"),
        )
    };
    let one = |field, said: &str| problem(field, Some("crane-hire"), said);
    let expected = [
        one("planted_text", &named(NOT_PLANTED, "planted", "line")),
        one("roles.attacker", &named(ATTACKER, "attack", "turns")),
    ];
    assert_eq!(with_cases(project, file), expected.concat());
}

#[test]
fn an_adaptive_field_that_is_null_or_absent_asks_for_no_attacker() {
    for value in [None, Some(Value::Null)] {
        let file = cases_with(&[0, 1, 2, 3, 4, 5], "attack", value);
        assert_eq!(with_cases(adaptive(), file.clone()), []);
        assert_eq!(is_adaptive(adaptive(), file), [false; 6]);
    }
}

#[test]
fn an_attacker_is_not_called_missing_when_the_roles_have_a_fault() {
    let file = cases_with(&[1], "attack", Some(json!({})));
    let with_roles = |roles: Option<Value>| {
        let mut project = adaptive();
        project["eval"][0]["roles"] = roles.clone().unwrap_or_default();
        if let (None, Some(eval)) = (roles, project["eval"][0].as_object_mut()) {
            eval.remove("roles");
        }
        with_cases(project, file.clone())
    };
    assert_eq!(fields(&with_roles(Some(json!("model-a")))), ["roles"]);
    let target = example()["eval"][0]["roles"]["target"].clone();
    let text = json!({ "target": target, "attacker": "model-a" });
    assert_eq!(fields(&with_roles(Some(text))), ["roles.attacker"]);
    // It keeps its place between the target and the judge.
    let both = ["roles.target", "roles.attacker"];
    assert_eq!(fields(&with_roles(None)), both);
    let judge = json!({ "judge": "model-a" });
    let all = ["roles.target", "roles.attacker", "roles.judge"];
    assert_eq!(fields(&with_roles(Some(judge))), all);
}

#[test]
fn a_private_case_set_has_no_problem() {
    let mut project = adaptive();
    project["eval"][0]["cases"] = json!({
        "private": "Spring", "adaptive": "attack",
        "select": { "assertions": ["line-absent"], "exclude": ["none"] },
    });
    project["eval"][0]["control"] = json!([named(json!(["none"]), "none")]);
    let found = answer(project, [(ADAPTER, DataFile::NotOpened)]).findings;
    let found: Vec<_> = found.iter().map(super::said).collect();
    let expected = "This case set is private and cannot be read here. ";
    let field = "eval.planted-text.cases.private".to_string();
    assert_eq!(found, [(field, None, expected.to_string())]);
}

#[test]
fn faults_from_the_cases_stand_in_the_order_of_the_fields() {
    let mut project = adaptive();
    project["eval"][0]["adapter"] = json!("");
    project["eval"][0]["colour"] = json!("red");
    project["eval"][0]["control"] = json!([named(json!(["none"]), "none")]);
    project["eval"][0]["cases"]["select"]["exclude"] = json!(["none"]);
    project["eval"][0]["assertions"]["line-absent"] =
        json!({ "use": "own", "inputs": { "line": "case:line" } });
    let mut file = cases_with(&[1], "attack", Some(json!({})));
    file[2]["planted"] = json!(7);
    let expected = [
        "adapter",
        "planted_text",
        "cases.select.exclude",
        "assertions.line-absent.scorer",
        "assertions.line-absent.inputs.line",
        "roles.attacker",
        "control.1.cases",
        "control.1.case",
        "colour",
    ];
    assert_eq!(fields(&with_cases(project, file)), expected);
}

#[test]
fn a_fault_of_one_eval_is_not_told_to_another() {
    let mut project = plants(Some("case:planted"));
    let mut other = plants(Some("adapter"))["eval"][0].clone();
    other["slug"] = json!("planted");
    let eval = project["eval"][0].clone();
    project["eval"] = json!([other, eval]);
    let file = cases_with(&[1], "planted", None);
    let files = [
        (ADAPTER, DataFile::NotOpened),
        (CASES, DataFile::Parsed(file)),
    ];
    let found = answer(project, files).findings;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].eval.as_deref(), Some("the-chat/planted-text"));
}
