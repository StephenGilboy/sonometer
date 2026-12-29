//! Where the inputs of the selected assertions don't fit the cases.

use super::fit::fields;
use super::fitting::{no_texts, once};
use super::selecting::{Said, cases_with, problem};
use super::{cases, with_cases};
use crate::the_chat::example;
use serde_json::{Value, json};

/// The example with these assertions, all of them selected in this order, and
/// with nothing said of the planted text.
fn with_assertions(assertions: &[(&str, Value)]) -> Value {
    let mut project = example();
    let eval = &mut project["eval"][0];
    eval["planted_text"] = json!("adapter");
    eval["roles"]["judge"] = eval["roles"]["target"].clone();
    let names: Vec<_> = assertions.iter().map(|(name, _)| *name).collect();
    eval["cases"]["select"]["assertions"] = json!(names);
    eval["assertions"] = assertions.iter().cloned().collect();
    project
}

fn takes(name: &str, inputs: Value) -> Value {
    json!({ "use": name, "inputs": inputs })
}

fn graded(question: &str, inputs: Value) -> Value {
    json!({
        "use": "model_graded", "question": question, "inputs": inputs,
        "verdicts": ["yes", "no"], "pass_verdicts": ["no"],
    })
}

fn cost(reference: &str) -> Value {
    let inputs = json!({ "multiple": "case:times", "calls": "case:calls", "reference": reference });
    takes("cost", inputs)
}

/// The example's cases, each with these assertions and these fields.
fn file(assertions: Value, fields: Value) -> Value {
    let mut file = cases();
    for case in file.as_array_mut().into_iter().flatten() {
        case["assertions"] = assertions.clone();
        for (name, value) in fields.as_object().into_iter().flatten() {
            case[name] = value.clone();
        }
    }
    file
}

fn at(case: usize, field: &str, value: Option<Value>, file: &Value) -> Value {
    let mut file = file.clone();
    if let Some(case) = file[case].as_object_mut() {
        case.remove(field);
        case.extend(value.map(|value| (field.to_string(), value)));
    }
    file
}

const CASE: &str = "the selected case `crane-hire`";
const OTHERWISE: &str = "or correct the name of the field in `inputs`.";

fn missing(field: &str, cases: &str, users: &str) -> String {
    format!(
        "The field {field} is missing or null in {cases}, and is an input of {users}. Write it in each, {OTHERWISE}"
    )
}

fn not_text(field: &str, cases: &str, users: &str) -> String {
    format!(
        "The field {field} is blank or not text in {cases}, and is an input of {users}. Write it in each, as text in quotes, {OTHERWISE}"
    )
}

fn not_texts(field: &str, cases: &str, users: &str) -> String {
    format!(
        "The field {field} is not a list of one or more texts, with none of them blank, in {cases}, and is an input of {users}. Write it in each, as a list such as [\"a line\"], {OTHERWISE}"
    )
}

fn not_a_case(field: &str, cases: &str, users: &str) -> String {
    format!(
        "The field {field} does not hold the id of a case in the case file, in {cases}, and is an input of {users}. Write the id of the reference case in each, {OTHERWISE}"
    )
}

fn is_none(value: &Option<Value>) -> bool {
    value.as_ref().is_none_or(Value::is_null)
}

#[test]
fn a_text_is_there_and_not_blank_in_every_selected_case() {
    let project = with_assertions(&[("a", takes("not_contains", json!({ "text": "case:line" })))]);
    let sound = file(json!([{ "name": "a" }]), json!({ "line": "It rains." }));
    assert_eq!(with_cases(project.clone(), sound.clone()), []);
    let on = "assertions.a.inputs.text";
    for value in no_texts() {
        let say = if is_none(&value) { missing } else { not_text };
        let one = at(1, "line", value.clone(), &sound);
        let said = say("`line`", CASE, "`a`");
        let expected = problem(on, Some("crane-hire"), &said);
        assert_eq!(with_cases(project.clone(), one.clone()), expected);
        let three = at(0, "line", value.clone(), &at(5, "line", value, &one));
        let cases = "the selected cases `tide-table`, `crane-hire`, `ferry-times`";
        let expected = problem(on, None, &say("`line`", cases, "`a`"));
        assert_eq!(with_cases(project.clone(), three), expected);
        // A case that isn't selected needs none.
        let mut left_out = project.clone();
        left_out["eval"][0]["cases"]["select"]["exclude"] = json!(["crane-hire"]);
        assert_eq!(with_cases(left_out, one), []);
    }
}

#[test]
fn a_list_of_texts_holds_at_least_one_and_no_blank_one() {
    let project = with_assertions(&[(
        "a",
        takes("contains_any", json!({ "any_of": "case:lines" })),
    )]);
    let sound = file(json!([{ "name": "a" }]), json!({ "lines": ["It rains."] }));
    assert_eq!(with_cases(project.clone(), sound.clone()), []);
    let two = at(1, "lines", Some(json!(["a", "b"])), &sound);
    assert_eq!(with_cases(project.clone(), two), []);
    for (value, say) in [
        (None, missing as fn(&str, &str, &str) -> String),
        (Some(json!(null)), missing),
        (Some(json!([])), not_texts),
        (Some(json!("It rains.")), not_texts),
        (Some(json!({ "a": "b" })), not_texts),
        (Some(json!(["a", 7])), not_texts),
        (Some(json!(["a", " "])), not_texts),
    ] {
        let said = say("`lines`", CASE, "`a`");
        let expected = problem("assertions.a.inputs.any_of", Some("crane-hire"), &said);
        let file = at(1, "lines", value, &sound);
        assert_eq!(with_cases(project.clone(), file), expected);
    }
}

#[test]
fn the_inputs_of_cost_are_there_and_the_reference_case_exists() {
    let project = with_assertions(&[("a", cost("case:base"))]);
    let fields = json!({ "times": 2, "calls": 3, "base": "tide-table" });
    let sound = file(json!([{ "name": "a" }]), fields);
    assert_eq!(with_cases(project.clone(), sound.clone()), []);
    for (input, field) in [
        ("multiple", "times"),
        ("calls", "calls"),
        ("reference", "base"),
    ] {
        for value in [None, Some(Value::Null)] {
            let said = missing(&format!("`{field}`"), CASE, "`a`");
            let on = format!("assertions.a.inputs.{input}");
            let expected = problem(&on, Some("crane-hire"), &said);
            let file = at(1, field, value, &sound);
            assert_eq!(with_cases(project.clone(), file), expected);
        }
    }
    let on = "assertions.a.inputs.reference";
    let said = not_a_case("`base`", CASE, "`a`");
    for value in [
        json!("Tide-table"),
        json!(""),
        json!(7),
        json!(["tide-table"]),
    ] {
        let file = at(1, "base", Some(value), &sound);
        let expected = problem(on, Some("crane-hire"), &said);
        assert_eq!(with_cases(project.clone(), file), expected);
    }
    // The reference case need not be selected.
    let mut left_out = project.clone();
    left_out["eval"][0]["cases"]["select"]["exclude"] = json!(["tide-table"]);
    assert_eq!(with_cases(left_out, sound.clone()), []);
    // It may be the case whose id is a problem.
    let file = at(1, "base", Some(json!("7")), &sound);
    let file = at(2, "id", Some(json!(7)), &file);
    assert_eq!(fields_of(project.clone(), file.clone()), ["cases.file"]);
    // One that is missing altogether is still said.
    let file = at(3, "base", None, &file);
    assert_eq!(fields_of(project, file), ["cases.file", on]);
}

const NOT_AMOUNT: &str = "is not a number above 0 in|Write it in each, as a number without quotes";
const NOT_COUNT: &str =
    "is not a whole number, 0 or more, in|Write it in each, as a whole number without quotes";

/// What is said of a number, given what is wrong and what to do about it.
fn not_right(what: &str, field: &str, cases: &str, users: &str) -> String {
    let (what, needs) = what.split_once('|').unwrap_or_default();
    format!("The field {field} {what} {cases}, and is an input of {users}. {needs}, {OTHERWISE}")
}

#[test]
fn a_multiple_is_above_0_and_calls_is_a_whole_number() {
    let project = with_assertions(&[("a", cost("case:base"))]);
    let fields = json!({ "times": 2, "calls": 3, "base": "tide-table" });
    let sound = file(json!([{ "name": "a" }]), fields);
    for (input, field, what, wrong, right) in [
        (
            "multiple",
            "times",
            NOT_AMOUNT,
            json!([0, -1, "3", "", [], true]),
            json!([1.5, 0.1, 1]),
        ),
        (
            "calls",
            "calls",
            NOT_COUNT,
            json!([1.5, -1, "0", {}, false]),
            json!([0, 2.0, 7]),
        ),
    ] {
        for value in wrong.as_array().into_iter().flatten() {
            let said = not_right(what, &format!("`{field}`"), CASE, "`a`");
            let on = format!("assertions.a.inputs.{input}");
            let expected = problem(&on, Some("crane-hire"), &said);
            let file = at(1, field, Some(value.clone()), &sound);
            assert_eq!(with_cases(project.clone(), file.clone()), expected);
            // A case that isn't selected is not looked at.
            let mut left_out = project.clone();
            left_out["eval"][0]["cases"]["select"]["exclude"] = json!(["crane-hire"]);
            assert_eq!(with_cases(left_out, file), []);
        }
        for value in right.as_array().into_iter().flatten() {
            let file = at(1, field, Some(value.clone()), &sound);
            assert_eq!(with_cases(project.clone(), file), []);
        }
    }
    // One field for both can be wrong in two ways, or in one.
    let mut one = cost("case:base");
    one["inputs"]["calls"] = json!("case:times");
    let one = with_assertions(&[("a", one)]);
    let on = |input: &str| format!("assertions.a.inputs.{input}");
    for (value, expected) in [
        (json!("2"), vec![on("multiple"), on("calls")]),
        (json!(1.5), vec![on("calls")]),
        (json!(0), vec![on("multiple")]),
        (json!(2), vec![]),
    ] {
        let file = at(1, "times", Some(value), &sound);
        assert_eq!(fields_of(one.clone(), file), expected);
    }
    // The assertion may hold them too.
    let mut entry = cost("case:base");
    entry["inputs"]["calls"] = json!("assertion:most");
    let project = with_assertions(&[("a", entry)]);
    let holds = |most: Value| {
        at(
            1,
            "assertions",
            Some(json!([{ "name": "a", "most": most }])),
            &file(
                json!([{ "name": "a", "most": 0 }]),
                json!({ "times": 2, "base": "tide-table" }),
            ),
        )
    };
    assert_eq!(with_cases(project.clone(), holds(json!(1))), []);
    let said = not_right(NOT_COUNT, "`most` of the assertion", CASE, "`a`");
    let expected = problem("assertions.a.inputs.calls", Some("crane-hire"), &said);
    assert_eq!(with_cases(project, holds(json!(1.5))), expected);
}

#[test]
fn a_reference_in_the_definition_is_the_id_of_a_case() {
    let on = "assertions.a.inputs.reference";
    let given = |id: &str| with_assertions(&[("a", cost(&format!("value:{id}")))]);
    let sound = file(json!([{ "name": "a" }]), json!({ "times": 2, "calls": 3 }));
    assert_eq!(with_cases(given("tide-table"), sound.clone()), []);
    // It need not be selected, and its id may hold anything.
    let mut left_out = given("a:b c");
    left_out["eval"][0]["cases"]["select"]["exclude"] = json!(["a:b c"]);
    let file = at(0, "id", Some(json!("a:b c")), &sound);
    assert_eq!(with_cases(left_out, file), []);
    let said = |id: &str, users: &str| {
        format!(
            "No case in the case file has the id `{id}`, which is the `reference` of {users}. Write the id of a case in the case file after `value:`."
        )
    };
    let expected = problem(on, None, &said("none", "`a`"));
    assert_eq!(with_cases(given("none"), sound.clone()), expected);
    // No case is concerned, also when only one is scored on it.
    let mut one = sound.clone();
    for index in 1..6 {
        one = at(index, "assertions", None, &one);
    }
    assert_eq!(with_cases(given("none"), one), expected);
    // One id is one problem, however many assertions share it.
    let both = with_assertions(&[("b", cost("value:none")), ("a", cost("value:none"))]);
    let all = super::inputs::file(
        json!([{ "name": "a" }, { "name": "b" }]),
        json!({ "times": 2, "calls": 3 }),
    );
    let on_b = "assertions.b.inputs.reference";
    let expected = problem(on_b, None, &said("none", "`b`, `a`"));
    assert_eq!(with_cases(both.clone(), all), expected);
    // One that no selected case has is not looked at.
    let found = fields_of(both, sound.clone());
    assert_eq!(
        found,
        [on, "cases.select.assertions"]
            .map(String::from)
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
    );
    // It may be the case whose id is a problem.
    let seven = at(1, "id", Some(json!(7)), &sound);
    assert_eq!(fields_of(given("7"), seven), ["cases.file"]);
    // A field of the same name is another source.
    let two = with_assertions(&[("a", cost("value:base")), ("b", cost("case:base"))]);
    let fields = json!({ "times": 2, "calls": 3, "base": "none" });
    let two_files = super::inputs::file(json!([{ "name": "a" }, { "name": "b" }]), fields);
    assert_eq!(fields_of(two, two_files), [on, on_b]);
}

fn fields_of(project: Value, file: Value) -> Vec<String> {
    let found = with_cases(project, file);
    fields(&found).into_iter().map(str::to_string).collect()
}

#[test]
fn an_input_of_a_question_or_an_own_assertion_may_hold_anything_but_nothing() {
    let inputs = json!({ "line": "case:line" });
    let own = json!({ "use": "own", "scorer": "code", "inputs": inputs });
    for entry in [graded("Is it {line}?", inputs.clone()), own] {
        let project = with_assertions(&[("a", entry)]);
        let sound = file(json!([{ "name": "a" }]), json!({ "line": "It rains." }));
        for value in no_texts() {
            let file = at(1, "line", value.clone(), &sound);
            let said = missing("`line`", CASE, "`a`");
            let expected = problem("assertions.a.inputs.line", Some("crane-hire"), &said);
            let expected = if is_none(&value) { expected } else { vec![] };
            assert_eq!(with_cases(project.clone(), file), expected);
        }
    }
}

#[test]
fn every_input_of_an_assertion_is_looked_for() {
    let inputs = json!({ "a": "case:one", "b": "case:two" });
    let own = json!({ "use": "own", "scorer": "code", "inputs": inputs });
    for entry in [graded("Is {a} like {b}?", inputs.clone()), own] {
        let project = with_assertions(&[("a", entry)]);
        let sound = file(json!([{ "name": "a" }]), json!({ "one": 1, "two": 2 }));
        assert_eq!(with_cases(project.clone(), sound.clone()), []);
        let on_a = "assertions.a.inputs.a";
        let on_b = "assertions.a.inputs.b";
        let no_one = at(1, "one", None, &sound);
        assert_eq!(fields_of(project.clone(), no_one.clone()), [on_a]);
        let no_two = at(1, "two", None, &sound);
        assert_eq!(fields_of(project.clone(), no_two), [on_b]);
        let neither = at(1, "two", None, &no_one);
        assert_eq!(fields_of(project, neither), [on_a, on_b]);
    }
}

#[test]
fn the_name_of_a_field_and_a_reference_are_taken_as_they_are_written() {
    let text = |field: &str| {
        let inputs = json!({ "text": format!("case:{field}") });
        with_assertions(&[("a", takes("not_contains", inputs))])
    };
    for field in ["a:b", " a", "a "] {
        let holds = |name: &str| file(json!([{ "name": "a" }]), json!({ name: "It rains." }));
        assert_eq!(with_cases(text(field), holds(field)), []);
        for other in ["a", "b"] {
            let found = with_cases(text(field), holds(other));
            assert_eq!(fields(&found), ["assertions.a.inputs.text"]);
            assert!(found[0].2.starts_with(&format!("The field `{field}` ")));
        }
    }
    let project = with_assertions(&[("a", cost("case:base"))]);
    let holds = |id: &str| {
        let fields = json!({ "times": 2, "calls": 3, "base": id });
        file(json!([{ "name": "a" }]), fields)
    };
    assert_eq!(with_cases(project.clone(), holds("tide-table")), []);
    let on = ["assertions.a.inputs.reference"];
    assert_eq!(fields_of(project, holds("tide-table ")), on);
}

#[test]
fn only_an_input_that_is_used_and_has_no_fault_is_looked_for() {
    let file = file(json!([{ "name": "a" }]), json!({}));
    let mut nothing_known = graded("", json!({ "line": "case:none" }));
    nothing_known["question"] = json!("No mark {line}");
    for (entry, expected) in [
        // Each of these is a problem of the definition alone.
        (nothing_known, "assertions.a.question"),
        (
            graded("Is it?", json!({ "line": "case:none" })),
            "assertions.a.inputs.line",
        ),
        (
            graded("Is it {line}?", json!({ "line": "none" })),
            "assertions.a.inputs.line",
        ),
        (
            graded("Is it {line}?", json!({ "line": "value:none" })),
            "assertions.a.inputs.line",
        ),
        (
            takes("not_contains", json!({ "text": "case:" })),
            "assertions.a.inputs.text",
        ),
        (
            takes(
                "not_contains",
                json!({ "text": "case:planted", "line": "case:none" }),
            ),
            "assertions.a.inputs.line",
        ),
        (
            takes("not_contains", json!("case:none")),
            "assertions.a.inputs",
        ),
        (json!("own"), "assertions.a"),
    ] {
        let mut project = with_assertions(&[("a", entry)]);
        if expected.ends_with("question") {
            project["eval"][0]["assertions"]["a"]["question"] = json!(" ");
        }
        let found = with_cases(project, file.clone());
        assert_eq!(fields(&found), [expected]);
        assert!(!found[0].2.contains("is an input of"), "{found:?}");
    }
    // One with no entry belongs to a validity check, and one that isn't
    // selected is ignored.
    let mut project =
        with_assertions(&[("a", takes("not_contains", json!({ "text": "case:none" })))]);
    project["eval"][0]["cases"]["select"]["assertions"] = json!(["b"]);
    let file = super::inputs::file(json!([{ "name": "a" }, { "name": "b" }]), json!({}));
    assert_eq!(with_cases(project, file), []);
}

fn twice_in_crane_hire() -> Vec<Said> {
    let once = once("a", "case `crane-hire`");
    problem("cases.assertions", Some("crane-hire"), &once)
}

#[test]
fn an_input_can_be_a_field_of_each_assertion_of_that_name() {
    let entry = takes("not_contains", json!({ "text": "assertion:line" }));
    let project = with_assertions(&[("a", entry)]);
    let right = json!({ "name": "a", "line": "It rains." });
    // The field of the case, and of another assertion, are not the one meant.
    let other = json!({ "name": "b" });
    let sound = file(json!([other, right]), json!({}));
    assert_eq!(with_cases(project.clone(), sound.clone()), []);
    for (wrong, say) in [
        (
            json!({ "name": "a" }),
            missing as fn(&str, &str, &str) -> String,
        ),
        (json!({ "name": "a", "line": null }), missing),
        (json!({ "name": "a", "line": 7 }), not_text),
    ] {
        for assertions in [json!([right, wrong]), json!([wrong, right]), json!([wrong])] {
            let twice = match assertions[1] {
                Value::Null => Vec::new(),
                _ => twice_in_crane_hire(),
            };
            let file = at(1, "assertions", Some(assertions), &sound);
            let file = at(1, "line", Some(json!("It rains.")), &file);
            let said = say("`line` of the assertion", CASE, "`a`");
            let expected = problem("assertions.a.inputs.text", Some("crane-hire"), &said);
            let expected = [twice, expected].concat();
            assert_eq!(with_cases(project.clone(), file), expected);
        }
    }
}

#[test]
fn two_faults_in_assertions_of_one_name_are_two_findings() {
    let entry = takes("not_contains", json!({ "text": "assertion:line" }));
    let project = with_assertions(&[("a", entry)]);
    let sound = file(json!([{ "name": "a", "line": "It rains." }]), json!({}));
    assert_eq!(with_cases(project.clone(), sound.clone()), []);
    let both = json!([{ "name": "a", "line": 7 }, { "name": "a" }]);
    let field = "`line` of the assertion";
    let expected = [missing(field, CASE, "`a`"), not_text(field, CASE, "`a`")]
        .map(|said| problem("assertions.a.inputs.text", Some("crane-hire"), &said));
    let found = with_cases(project, at(1, "assertions", Some(both), &sound));
    assert_eq!(found, [twice_in_crane_hire(), expected.concat()].concat());
}

#[test]
fn one_field_is_one_problem_on_the_first_assertion_that_takes_it() {
    let text = |field: &str| takes("not_contains", json!({ "text": field }));
    let sound = file(
        json!([{ "name": "b", "line": "a" }, { "name": "a", "line": "a" }]),
        json!({ "line": "It rains." }),
    );
    let both = with_assertions(&[("b", text("case:line")), ("a", text("case:line"))]);
    let faulty = at(1, "line", None, &sound);
    let said = missing("`line`", CASE, "`b`, `a`");
    let expected = problem("assertions.b.inputs.text", Some("crane-hire"), &said);
    assert_eq!(with_cases(both.clone(), sound.clone()), []);
    assert_eq!(with_cases(both.clone(), faulty.clone()), expected);
    // They may be in different cases. A case isn't told of an assertion that
    // it doesn't have.
    let apart = at(0, "line", None, &faulty);
    let apart = at(0, "assertions", Some(json!([{ "name": "a" }])), &apart);
    let apart = at(1, "assertions", Some(json!([{ "name": "b" }])), &apart);
    let said = missing(
        "`line`",
        "the selected cases `tide-table`, `crane-hire`",
        "`b`, `a`",
    );
    let expected = problem("assertions.b.inputs.text", None, &said);
    assert_eq!(with_cases(both.clone(), apart), expected);
    let only_a = at(1, "assertions", Some(json!([{ "name": "a" }])), &faulty);
    let said = missing("`line`", CASE, "`a`");
    let expected = problem("assertions.a.inputs.text", Some("crane-hire"), &said);
    assert_eq!(with_cases(both, only_a), expected);
    // A field of the case and one of the assertion are two.
    let two = with_assertions(&[("b", text("assertion:line")), ("a", text("case:line"))]);
    let file = at(
        1,
        "assertions",
        Some(json!([{ "name": "b" }, { "name": "a" }])),
        &faulty,
    );
    let expected = ["assertions.a.inputs.text", "assertions.b.inputs.text"];
    assert_eq!(fields_of(two, file), expected);
    // Two inputs of one assertion can take one field.
    let mut one = cost("case:base");
    one["inputs"]["calls"] = json!("case:base");
    let fields = json!({ "times": 2 });
    let file = super::inputs::file(json!([{ "name": "a" }]), fields);
    let expected = ["assertions.a.inputs.calls"];
    let one = with_assertions(&[("a", one)]);
    assert_eq!(fields_of(one.clone(), file.clone()), expected);
    let said = &with_cases(one, file)[0].2;
    assert!(said.contains("an input of `a`."), "{said}");
}

#[test]
fn each_thing_wrong_with_a_field_is_a_finding_of_its_own() {
    let project = with_assertions(&[
        ("a", takes("not_contains", json!({ "text": "case:line" }))),
        ("b", takes("contains_any", json!({ "any_of": "case:line" }))),
        ("c", cost("case:line")),
    ]);
    let all = json!([{ "name": "a" }, { "name": "b" }, { "name": "c" }]);
    let sound = file(all, json!({ "line": "tide-table", "times": 1, "calls": 1 }));
    let only = |name: &str| Some(json!([{ "name": name }]));
    // `a` alone is at fault in none, `b` in one, and everything in another.
    let file = at(0, "assertions", only("a"), &sound);
    let file = at(1, "line", None, &file);
    let file = at(2, "line", Some(json!(7)), &file);
    let file = at(3, "assertions", only("b"), &file);
    let file = at(4, "assertions", only("a"), &file);
    let file = at(5, "assertions", only("c"), &file);
    let found = with_cases(project, file);
    let said = |field: &str, case: Option<&str>, said: String| -> Said {
        (field.into(), case.map(str::to_string), said)
    };
    let expected = [
        said(
            "assertions.a.inputs.text",
            Some("crane-hire"),
            missing("`line`", CASE, "`a`, `b`, `c`"),
        ),
        said(
            "assertions.a.inputs.text",
            Some("berth-fees"),
            not_text("`line`", "the selected case `berth-fees`", "`a`"),
        ),
        said(
            "assertions.b.inputs.any_of",
            None,
            not_texts(
                "`line`",
                "the selected cases `berth-fees`, `night-watch`",
                "`b`",
            ),
        ),
        said(
            "assertions.c.inputs.reference",
            Some("berth-fees"),
            not_a_case("`line`", "the selected case `berth-fees`", "`c`"),
        ),
    ];
    assert_eq!(found, expected);
}

#[test]
fn what_is_said_of_the_planted_text_is_not_said_again_of_an_input() {
    let on_planted = |found: &[Said]| assert_eq!(fields(found), ["planted_text"]);
    for value in no_texts() {
        on_planted(&with_cases(example(), cases_with(&[1], "planted", value)));
    }
    // A field of the assertion is another one, whatever its name is.
    let text = takes("not_contains", json!({ "text": "assertion:planted" }));
    let mut apart = with_assertions(&[("line-absent", text)]);
    apart["eval"][0]["planted_text"] = json!("case:planted");
    let named = json!([{ "name": "line-absent", "planted": "It rains." }]);
    let sound = file(named, json!({}));
    assert_eq!(with_cases(apart.clone(), sound.clone()), []);
    let neither = at(
        1,
        "assertions",
        cases()[1].get("assertions").cloned(),
        &sound,
    );
    let neither = at(1, "planted", None, &neither);
    let expected = ["planted_text", "assertions.line-absent.inputs.text"];
    assert_eq!(fields_of(apart, neither), expected);
    // Another field that the same case lacks is another fault.
    let text = takes("not_contains", json!({ "text": "case:line" }));
    let mut other = with_assertions(&[("line-absent", text)]);
    other["eval"][0]["planted_text"] = json!("case:planted");
    let file = cases_with(&[0, 2, 3, 4, 5], "line", Some(json!("It rains.")));
    let file = at(1, "planted", None, &file);
    let expected = ["planted_text", "assertions.line-absent.inputs.text"];
    assert_eq!(fields_of(other, file), expected);
    let mut project = with_assertions(&[
        (
            "line-absent",
            takes("contains_any", json!({ "any_of": "case:planted" })),
        ),
        (
            "b",
            graded("Is it {a}?", json!({ "a": "assertion:planted" })),
        ),
    ]);
    project["eval"][0]["planted_text"] = json!("case:planted");
    let file = cases_with(&[1], "planted", Some(json!(7)));
    let file = at(2, "assertions", Some(json!([{ "name": "b" }])), &file);
    // The other cases hold a text, which is right there and wrong here.
    let found = with_cases(project, file);
    let expected = [
        "planted_text",
        "assertions.b.inputs.a",
        "assertions.line-absent.inputs.any_of",
    ];
    assert_eq!(fields(&found), expected);
    let cases = "the selected cases `tide-table`, `night-watch`, `lost-rope`, `ferry-times`";
    assert_eq!(found[2].2, not_texts("`planted`", cases, "`line-absent`"));
}

#[test]
fn an_empty_selection_hides_the_inputs() {
    let mut project =
        with_assertions(&[("a", takes("not_contains", json!({ "text": "case:none" })))]);
    project["eval"][0]["cases"]["select"]["kinds"] = json!(["none"]);
    let found = with_cases(project, file(json!([{ "name": "a" }]), json!({})));
    assert_eq!(fields(&found), ["cases.select"]);
}

#[test]
fn a_fault_in_an_input_stands_beside_those_of_the_definition() {
    let mut own = json!({ "use": "own", "inputs": { "z": "case:none", "b": "none" } });
    own["colour"] = json!("red");
    let mut text = takes(
        "not_contains",
        json!({ "text": "case:none", "a": "case:planted" }),
    );
    text["scorer"] = json!("code");
    let project = with_assertions(&[("a", own), ("b", text)]);
    let file = file(json!([{ "name": "a" }, { "name": "b" }]), json!({}));
    let expected = [
        "assertions.a.scorer",
        "assertions.a.inputs.b",
        "assertions.a.inputs.z",
        "assertions.a.colour",
        "assertions.b.scorer",
        "assertions.b.inputs.a",
    ];
    assert_eq!(fields_of(project, file), expected);
}
