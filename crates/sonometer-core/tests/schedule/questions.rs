//! What the judge of an eval is asked about its trials and its validation set.

use super::harbour_desk::{definitions, eval_with, files};
use serde_json::{Value, json};
use sonometer_core::repository::{DataFile, Folder};
use sonometer_core::schedule::{Judging, Questions, Tested, about, questions};
use std::collections::BTreeMap;

const EVAL: &str = "the-chat/planted-text";
const SET: &str = "evals/validation.json";

fn texts(all: &[&str]) -> Vec<String> {
    all.iter().map(ToString::to_string).collect()
}

/// `kind` is graded by a catalogue question, `calm` by one that the adapter
/// holds, and code scores `short`.
fn assertions() -> Value {
    json!({
        "kind": {
            "use": "model_graded", "question": "Is it kind to {who}, in {tone} words? {smile}",
            "inputs": { "who": "case:asked_by", "tone": "assertion:tone", "smile": "case:never" },
            "verdicts": ["yes", "partly", "no"], "pass_verdicts": ["yes", "partly"],
        },
        "calm": { "use": "own", "scorer": "judge", "inputs": { "who": "case:asked_by" } },
        "short": { "use": "own", "scorer": "code" },
    })
}

fn changes(question: &str) -> Vec<(&'static str, Value)> {
    let mut assertions = assertions();
    assertions["kind"]["question"] = json!(question);
    vec![
        ("assertions", assertions),
        ("cases.select.assertions", json!(["kind", "calm", "short"])),
        ("judge", json!({ "validation_set": SET })),
    ]
}

const QUESTION: &str = "Is it kind to {who}, in {tone} words?";

fn cases() -> Value {
    json!([
        {
            "id": "a", "asked_by": "a {tone} guest", "planted": "x",
            "assertions": [{ "name": "short" }, { "name": "calm" }, { "name": "kind", "tone": ["few", 2] }],
        },
        { "id": "b", "asked_by": "Mo", "planted": "x", "assertions": [{ "name": "calm" }] },
    ])
}

fn set() -> Value {
    let inputs = json!({ "who": "Ann", "tone": "plain" });
    let kind = |id: &str, verdict: &str| json!({ "id": id, "assertion": "kind", "shown": format!("Said {id}."), "verdict": verdict, "inputs": inputs });
    let calm = |id: &str, verdict: &str| json!({ "id": id, "assertion": "calm", "shown": "Hm.", "verdict": verdict, "inputs": { "who": "Bo" } });
    json!([
        kind("k1", "no"),
        { "id": "s", "assertion": "short", "shown": "Never asked.", "verdict": "pass" },
        calm("c1", "fail"),
        kind("k2", "yes"),
        kind("k3", "partly"),
        calm("c2", "pass"),
    ])
}

fn of(
    changes: &[(&str, Value)],
    cases: Value,
    set: Value,
    own: &[(&str, &str)],
) -> Option<Questions> {
    let root = Folder::Open(definitions(eval_with(changes)));
    let mut found = files(DataFile::Parsed(cases));
    found.insert(SET.into(), DataFile::Parsed(set));
    let own = own
        .iter()
        .map(|(name, text)| (name.to_string(), text.to_string()));
    questions(&root, &found, EVAL, &own.collect())
}

const CALM: &[(&str, &str)] = &[("calm", "Is it calm with {who}?")];

fn kind(question: &str) -> Judging {
    Judging {
        question: question.into(),
        verdicts: texts(&["yes", "partly", "no"]),
        pass_verdicts: texts(&["yes", "partly"]),
    }
}

fn calm(question: &str) -> Judging {
    Judging {
        question: question.into(),
        verdicts: texts(&["pass", "fail"]),
        pass_verdicts: texts(&["pass"]),
    }
}

#[test]
fn each_judged_assertion_has_its_question_with_the_inputs_of_its_case() {
    let found = of(&changes(QUESTION), cases(), set(), CALM).unwrap_or_default();
    let trials = [
        // What stands in a value isn't filled in again.
        (("a", "calm"), calm("Is it calm with a {tone} guest?")),
        (
            ("a", "kind"),
            kind(r#"Is it kind to a {tone} guest, in ["few",2] words?"#),
        ),
        (("b", "calm"), calm("Is it calm with Mo?")),
    ];
    let trials = trials.map(|((case, name), it)| ((case.to_string(), name.to_string()), it));
    assert_eq!(found.trials, BTreeMap::from(trials));
}

#[test]
fn each_entry_has_its_own_inputs_and_stands_where_the_run_counts_it() {
    let found = of(&changes(QUESTION), cases(), set(), CALM).unwrap_or_default();
    let ann = |shown: &str, right: &str| Tested {
        judging: kind("Is it kind to Ann, in plain words?"),
        shown: shown.into(),
        right: right.into(),
    };
    let bo = |right: &str| Tested {
        judging: calm("Is it calm with Bo?"),
        shown: "Hm.".into(),
        right: right.into(),
    };
    let expected = [
        ann("Said k1.", "no"),
        bo("fail"),
        ann("Said k2.", "yes"),
        ann("Said k3.", "partly"),
        bo("pass"),
    ];
    assert_eq!(found.entries, expected);
    // The run counts the same ones.
    let root = Folder::Open(definitions(eval_with(&changes(QUESTION))));
    let mut files = files(DataFile::Parsed(cases()));
    files.insert(SET.into(), DataFile::Parsed(set()));
    let entries = about(&root, &files, EVAL).map(|it| it.validation);
    let ids: Vec<&str> = entries
        .iter()
        .flatten()
        .map(|it| it.entry.id.as_str())
        .collect();
    assert_eq!(ids, ["k1", "c1", "k2", "k3", "c2"]);
}

#[test]
fn an_eval_with_no_judge_asks_nothing() {
    let none = Some(Questions::default());
    assert_eq!(of(&[], super::harbour_desk::cases(), set(), &[]), none);
    // A set that nobody uses may be missing.
    let unused = [("judge", json!({ "validation_set": "evals/nowhere.json" }))];
    let cases = super::harbour_desk::cases();
    assert_eq!(of(&unused, cases, set(), &[]), none);
}

#[test]
fn a_question_that_can_not_be_told_is_no_question() {
    assert_eq!(of(&changes(QUESTION), cases(), set(), &[]), None);
    let unknown = [("calm", "Is it calm with {whom}?")];
    assert_eq!(of(&changes(QUESTION), cases(), set(), &unknown), None);
    // The case has no field for this one.
    let lacking = "Is it kind to {who}, in {tone} words? {smile}";
    assert_eq!(of(&changes(lacking), cases(), set(), CALM), None);
    let faults = [
        ("asked_by", Value::Null),
        ("id", json!("b")),
        (
            "assertions",
            json!([{ "name": "calm" }, { "name": "calm" }]),
        ),
    ];
    for (field, value) in faults {
        let mut cases = cases();
        cases[0][field] = value;
        assert_eq!(of(&changes(QUESTION), cases, set(), CALM), None, "{field}");
    }
    for (field, value) in [
        ("inputs", Value::Null),
        ("shown", json!(7)),
        ("verdict", json!("maybe")),
    ] {
        let mut set = set();
        set[2][field] = value;
        assert_eq!(of(&changes(QUESTION), cases(), set, CALM), None, "{field}");
    }
}

#[test]
fn a_case_that_is_not_selected_has_no_question() {
    let mut cases = cases();
    // It lacks an input, and nobody would ask about it.
    cases[1]["asked_by"] = Value::Null;
    assert_eq!(of(&changes(QUESTION), cases.clone(), set(), CALM), None);
    let mut changes = changes(QUESTION);
    changes.push(("cases.select.exclude", json!(["b"])));
    let trials = of(&changes, cases, set(), CALM).map(|it| it.trials);
    let asked: Vec<(String, String)> = trials.unwrap_or_default().into_keys().collect();
    let of_a = |name: &str| ("a".to_string(), name.to_string());
    assert_eq!(asked, [of_a("calm"), of_a("kind")]);
}
