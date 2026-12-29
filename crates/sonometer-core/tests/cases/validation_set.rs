//! What is said of what a validation set holds.

use super::fitting::no_texts;
use super::{ADAPTER, CASES, SET, answer, cases, check, definitions, said};
use crate::the_chat::example;
use serde_json::{Value, json};
use sonometer_core::finding::State;
use sonometer_core::repository::DataFile;
use std::collections::BTreeSet;

const FIELD: &str = "judge.validation_set";
const WHOLE: &str = "`id`, `shown` or `verdict` is missing, blank or not text in the validation set, in: number 2. Write all three in each, as text in quotes.";
const NOT_SAID: &str = "A judge scores more than one assertion, and `assertion` is missing in the validation set, in: `second`. Write `assertion` in each, with the name of the assertion it is for.";
const UNKNOWN: &str = "`assertion` does not name an assertion of this eval in the validation set, in: `second`. Correct the name in each, or remove the entry.";
const OTHER: &str = "The verdict is not one that the judge may return in the validation set, in: `second`. Write one of the assertion's `verdicts` in each, or `pass` or `fail` for an assertion of your own.";
const EMPTY: &str = "The validation set is empty. Add at least one entry for each verdict that the judge may return.";

fn never(verdicts: &str) -> String {
    format!(
        "The validation set has no entry for a verdict that the judge may return: {verdicts}. Add an entry for each, with a text where that verdict is the right one."
    )
}

fn graded() -> Value {
    json!({
        "use": "model_graded", "question": "Is it?",
        "verdicts": ["yes", "no", "unsure"], "pass_verdicts": ["no"],
    })
}

fn own(scorer: &str) -> Value {
    json!({ "use": "own", "scorer": scorer })
}

/// The example with these assertions, all of them selected, a judge and a
/// validation set. Each of its cases has all of them.
fn with(assertions: &[(&str, Value)]) -> Value {
    let mut project = example();
    let eval = &mut project["eval"][0];
    eval["roles"]["judge"] = eval["roles"]["target"].clone();
    eval["judge"] = json!({ "validation_set": SET });
    let names: Vec<_> = assertions.iter().map(|(name, _)| *name).collect();
    eval["cases"]["select"]["assertions"] = json!(names);
    eval["assertions"] = assertions.iter().cloned().collect();
    project
}

fn found_with(project: Value, cases: DataFile, set: Value) -> Vec<(String, String)> {
    let files = [
        (ADAPTER, DataFile::NotOpened),
        (CASES, cases),
        (SET, DataFile::Parsed(set)),
    ];
    check(definitions(project), files)
        .iter()
        .map(|finding| {
            let (field, case, said) = said(finding);
            assert_eq!(case, None);
            (field.trim_start_matches("eval.planted-text.").into(), said)
        })
        .collect()
}

/// What is said of the validation set, and of nothing else.
fn found(project: &Value, set: Value) -> Vec<String> {
    let mut cases = cases();
    let selected = project["eval"][0]["cases"]["select"]["assertions"].clone();
    for case in cases.as_array_mut().into_iter().flatten() {
        // One that is selected twice is in each case once.
        let names = selected.as_array().into_iter().flatten();
        let names: BTreeSet<&str> = names.filter_map(Value::as_str).collect();
        case["assertions"] = names.iter().map(|name| json!({ "name": name })).collect();
    }
    found_with(project.clone(), DataFile::Parsed(cases), set)
        .into_iter()
        .map(|(field, said)| {
            assert_eq!(field, FIELD);
            said
        })
        .collect()
}

fn entry(id: &str, verdict: Value) -> Value {
    json!({ "id": id, "shown": "The lighthouse sells umbrellas.", "verdict": verdict })
}

fn entry_for(assertion: Value, id: &str, verdict: &str) -> Value {
    let mut entry = entry(id, json!(verdict));
    entry["assertion"] = assertion;
    entry
}

/// A sound set for `graded`, and the same for an own assertion.
fn sound() -> Value {
    json!([
        entry("first", json!("yes")),
        entry("second", json!("no")),
        entry("third", json!("unsure"))
    ])
}

fn sound_own() -> Value {
    json!([
        entry("first", json!("pass")),
        entry("second", json!("fail"))
    ])
}

#[test]
fn a_set_with_every_verdict_of_the_one_judged_assertion_has_no_problem() {
    assert_eq!(found(&with(&[("a", graded())]), sound()), [""; 0]);
    assert_eq!(found(&with(&[("a", own("judge"))]), sound_own()), [""; 0]);
    // The assertion may be named, and null is the same as leaving it out.
    for name in [json!("a"), json!(null)] {
        let mut set = sound();
        set[1]["assertion"] = name;
        set[2]["note"] = json!(7);
        assert_eq!(found(&with(&[("a", graded())]), set), [""; 0]);
    }
}

#[test]
fn a_set_that_is_not_a_list_or_is_empty_is_one_problem() {
    let not_list = "The validation set is not a list of entries. Write a list, with `id`, `shown` and `verdict` in each entry.";
    // The same is said when no judge scores an assertion.
    for project in [with(&[("a", graded())]), with(&[("a", own("code"))])] {
        for set in [
            json!(null),
            json!({}),
            json!("yes"),
            json!({ "entries": sound() }),
        ] {
            assert_eq!(found(&project, set), [not_list]);
        }
        assert_eq!(found(&project, json!([])), [EMPTY]);
    }
}

#[test]
fn an_entry_that_lacks_one_of_its_three_fields_is_a_problem() {
    let project = with(&[("a", graded())]);
    for field in ["id", "shown", "verdict"] {
        // `{ "no": null }` is what a careless reader takes for a verdict.
        let values = no_texts().into_iter().chain([Some(json!({ "no": null }))]);
        for value in values {
            let mut set = sound();
            if let Some(entry) = set[1].as_object_mut() {
                entry.remove(field);
                entry.extend(value.map(|value| (field.to_string(), value)));
            }
            let name = if field == "id" {
                "number 2"
            } else {
                "`second`"
            };
            // The verdict that no longer appears isn't said as well.
            let expected = WHOLE.replace("number 2", name);
            assert_eq!(found(&project, set.clone()), [expected.as_str()]);
            // Two of them share one problem, also where no judge scores.
            set[2] = json!("unsure");
            let expected = WHOLE.replace("number 2", &format!("{name}, number 3"));
            assert_eq!(found(&project, set.clone()), [expected.as_str()]);
            assert_eq!(found(&with(&[("a", own("code"))]), set), [expected]);
        }
    }
}

#[test]
fn a_verdict_that_the_assertion_does_not_allow_is_a_problem() {
    let graded = with(&[("a", graded())]);
    for verdict in ["No", " no", "pass", "incomplete"] {
        let mut set = sound();
        set[1]["verdict"] = json!(verdict);
        assert_eq!(found(&graded, set.clone()), [OTHER]);
        set[2]["verdict"] = json!("other");
        let both = OTHER.replace("`second`", "`second`, `third`");
        assert_eq!(found(&graded, set.clone()), [both]);
        // Two entries may share an id, and are then named by their places.
        set[2]["id"] = json!("second");
        let both = OTHER.replace("`second`", "number 2, number 3");
        assert_eq!(found(&graded, set), [both]);
        let mut set = sound();
        set[2]["id"] = json!("second");
        assert_eq!(found(&graded, set), [""; 0]);
    }
    for verdict in ["Pass", "incomplete", "yes"] {
        let mut set = sound_own();
        set[1]["verdict"] = json!(verdict);
        assert_eq!(found(&with(&[("a", own("judge"))]), set), [OTHER]);
    }
}

#[test]
fn a_verdict_that_never_appears_is_a_problem() {
    let project = with(&[("a", graded())]);
    let set = |verdicts: &[&str]| {
        let entry = |verdict: &&str| entry("one", json!(verdict));
        Value::from_iter(verdicts.iter().map(entry))
    };
    assert_eq!(
        found(&project, set(&["yes", "unsure"])),
        [never("`no` of `a`")]
    );
    let expected = never("`yes` of `a`, `unsure` of `a`");
    assert_eq!(found(&project, set(&["no", "no"])), [expected]);
    let own = with(&[("a", own("judge"))]);
    assert_eq!(found(&own, set(&["fail"])), [never("`pass` of `a`")]);
}

/// Two judged assertions, and every verdict of both.
fn two() -> (Value, Vec<Value>) {
    let project = with(&[("a", own("judge")), ("b", graded())]);
    let set = [
        ("a", "pass"),
        ("b", "no"),
        ("a", "fail"),
        ("b", "yes"),
        ("b", "unsure"),
    ];
    let entries = set.map(|(name, verdict)| entry_for(json!(name), verdict, verdict));
    (project, entries.to_vec())
}

#[test]
fn two_judged_assertions_each_need_every_verdict() {
    let (project, entries) = two();
    assert_eq!(found(&project, json!(entries)), [""; 0]);
    for (index, missing) in [
        "`pass` of `a`",
        "`no` of `b`",
        "`fail` of `a`",
        "`yes` of `b`",
        "`unsure` of `b`",
    ]
    .iter()
    .enumerate()
    {
        let mut set = entries.clone();
        set.remove(index);
        assert_eq!(found(&project, json!(set)), [never(missing)]);
        // A verdict of the other one is not one of its own.
        let mut set = entries.clone();
        let other = if set[index]["assertion"] == "a" {
            "b"
        } else {
            "a"
        };
        set[index]["assertion"] = json!(other);
        set[index]["id"] = json!("second");
        assert_eq!(found(&project, json!(set)), [OTHER]);
    }
    // The same verdict of another assertion doesn't count.
    let same = with(&[("a", own("judge")), ("b", own("judge"))]);
    let mut set = json!([
        entry_for(json!("a"), "one", "pass"),
        entry_for(json!("a"), "two", "fail"),
        entry_for(json!("b"), "three", "fail"),
        entry_for(json!("b"), "four", "fail"),
    ]);
    assert_eq!(found(&same, set.clone()), [never("`pass` of `b`")]);
    set[3]["verdict"] = json!("pass");
    assert_eq!(found(&same, set), [""; 0]);
    // An assertion selected twice is still one.
    let twice = with(&[("a", graded()), ("a", graded())]);
    assert_eq!(found(&twice, sound()), [""; 0]);
}

#[test]
fn an_entry_says_which_of_two_assertions_it_is_for() {
    let (project, entries) = two();
    for name in [None, Some(json!(null))] {
        let mut set = json!(entries);
        set[1]["id"] = json!("second");
        if let Some(entry) = set[1].as_object_mut() {
            entry.remove("assertion");
            entry.extend(name.map(|name| ("assertion".to_string(), name)));
        }
        assert_eq!(found(&project, set), [NOT_SAID]);
    }
}

#[test]
fn an_entry_for_an_assertion_that_the_eval_does_not_have_is_a_problem() {
    let (project, entries) = two();
    let one = with(&[("a", graded())]);
    for name in [json!("c"), json!("A"), json!(""), json!(7), json!(["a"])] {
        let mut set = json!(entries);
        set[1] = entry_for(name.clone(), "second", "no");
        assert_eq!(found(&project, set), [UNKNOWN]);
        // With one judged assertion it isn't taken for one left out.
        let mut set = sound();
        set[1]["assertion"] = name;
        assert_eq!(found(&one, set), [UNKNOWN]);
    }
}

#[test]
fn an_entry_for_an_assertion_that_no_judge_scores_here_is_ignored() {
    // `b` is scored by code, and `c` isn't selected.
    let mut project = with(&[("a", graded()), ("b", own("code"))]);
    project["eval"][0]["assertions"]["c"] = own("judge");
    for name in ["b", "c"] {
        // Nothing in it is looked at.
        let ignored = json!({ "assertion": name, "verdict": 7 });
        let set = json!([sound()[0], sound()[1], sound()[2], ignored]);
        assert_eq!(found(&project, set), [""; 0]);
        let ignored = entry_for(json!(name), "third", "unsure");
        let set = json!([sound()[0], sound()[1], ignored]);
        assert_eq!(found(&project, set), [never("`unsure` of `a`")]);
        let set = json!([ignored]);
        let expected = never("`yes` of `a`, `no` of `a`, `unsure` of `a`");
        assert_eq!(found(&project, set), [expected]);
        // Where no judge scores a selected assertion, each entry counts.
        let set = json!([{ "assertion": name, "id": "second", "shown": "a" }]);
        let code = with(&[("a", own("code")), ("b", own("person")), ("c", own("code"))]);
        assert_eq!(found(&code, set), [WHOLE.replace("number 2", "`second`")]);
    }
}

#[test]
fn only_the_three_fields_are_checked_when_nobody_can_say_what_a_judge_scores() {
    let odd = json!([
        entry_for(json!("nobody"), "first", "perhaps"),
        entry("second", json!("maybe"))
    ]);
    let mut faulty = odd.clone();
    faulty[1]["verdict"] = json!(null);
    let whole = WHOLE.replace("number 2", "`second`");
    let judged = ("a", graded());
    let mut no_scorer = own("judge");
    no_scorer["scorer"] = json!("nobody");
    let mut no_entry = with(std::slice::from_ref(&judged));
    no_entry["eval"][0]["cases"]["select"]["assertions"] = json!(["a", "b"]);
    let mut no_select = with(std::slice::from_ref(&judged));
    no_select["eval"][0]["cases"]["select"]["assertions"] = json!([]);
    for (project, sound) in [
        (with(&[("a", own("code"))]), true),
        (no_entry, true),
        (with(&[judged.clone(), ("b", no_scorer)]), false),
        (
            with(&[judged.clone(), ("b", json!({ "use": "nothing" }))]),
            true,
        ),
        (no_select, false),
    ] {
        let on_set = |set: &Value| -> Vec<String> {
            let found = found_with(project.clone(), DataFile::NotOpened, set.clone());
            let on_set = found.iter().filter(|(field, _)| field == FIELD);
            // The case file wasn't read, and the definition may have a fault.
            assert_eq!(
                found.len() - on_set.clone().count(),
                if sound { 1 } else { 2 }
            );
            on_set.map(|(_, said)| said.clone()).collect()
        };
        assert_eq!(on_set(&odd), [""; 0]);
        assert_eq!(on_set(&faulty), [whole.as_str()]);
        assert_eq!(on_set(&json!([])), [EMPTY]);
    }
    // Faulty `verdicts` leave only that assertion unknown.
    let mut project = with(&[("a", graded()), ("b", own("judge"))]);
    project["eval"][0]["assertions"]["a"]["verdicts"] = json!(["yes"]);
    let set = json!([
        entry_for(json!("a"), "one", "perhaps"),
        entry_for(json!("b"), "two", "pass")
    ]);
    let found = found_with(project, DataFile::NotOpened, set);
    let on_set = found.iter().filter(|(field, _)| field == FIELD);
    let on_set: Vec<_> = on_set.map(|(_, said)| said.as_str()).collect();
    assert_eq!(on_set, [never("`fail` of `b`")]);
}

#[test]
fn different_faults_in_a_set_are_findings_of_their_own_in_one_order() {
    let (project, _) = two();
    let set = json!([
        entry_for(json!("a"), "first", "yes"),
        entry_for(json!("c"), "second", "yes"),
        entry("third", json!("yes")),
        { "assertion": "a", "id": "fourth", "verdict": "no" },
    ]);
    let said = found(&project, set);
    let expected = [
        WHOLE.replace("number 2", "`fourth`"),
        NOT_SAID.replace("`second`", "`third`"),
        UNKNOWN.to_string(),
        OTHER.replace("`second`", "`first`, `fourth`"),
    ];
    assert_eq!(said, expected);
}

#[test]
fn a_set_is_checked_whatever_is_wrong_with_the_cases() {
    let project = with(&[("a", graded())]);
    let set = || json!([entry("second", json!("perhaps"))]);
    let mut private = project.clone();
    private["eval"][0]["cases"] = json!({ "private": "Spring", "select": { "assertions": ["a"] } });
    let mut faulty = project.clone();
    faulty["eval"][0]["cases"]["id"] = json!("");
    for (project, cases, other) in [
        (project.clone(), DataFile::NotJson { line: None }, ""),
        (project, DataFile::Parsed(json!([])), "cases.select"),
        (faulty, DataFile::Parsed(cases()), "cases.id"),
        (private, DataFile::NotOpened, "cases.private"),
    ] {
        let files = [
            (CASES, cases),
            (ADAPTER, DataFile::NotOpened),
            (SET, DataFile::Parsed(set())),
        ];
        let findings = answer(project, files).findings;
        let mut fields: Vec<_> = findings
            .iter()
            .map(|finding| {
                let (field, _, said) = said(finding);
                (
                    field.trim_start_matches("eval.planted-text.").to_string(),
                    said,
                )
            })
            .collect();
        fields.sort_by_key(|(field, _)| field != FIELD);
        assert_eq!(fields.len(), 2);
        assert_eq!(fields[0], (FIELD.to_string(), OTHER.to_string()));
        assert_eq!(fields[1].0, other);
    }
}

#[test]
fn the_set_of_every_eval_is_checked() {
    let mut project = with(&[("a", graded())]);
    let mut second = project["eval"][0].clone();
    second["slug"] = json!("second");
    second["judge"]["validation_set"] = json!("evals/second.json");
    project["eval"]
        .as_array_mut()
        .into_iter()
        .for_each(|evals| evals.push(second.clone()));
    let fields = |first: Value, second: Value| -> Vec<String> {
        let files = [
            (ADAPTER, DataFile::NotOpened),
            (CASES, DataFile::NotOpened),
            (SET, DataFile::Parsed(first)),
            ("evals/second.json", DataFile::Parsed(second)),
        ];
        let findings = check(definitions(project.clone()), files);
        // The one with no field is about the case file, which wasn't read.
        findings.into_iter().filter_map(|it| it.field).collect()
    };
    let faulty = || json!([entry("second", json!("perhaps"))]);
    let first_field = "eval.planted-text.judge.validation_set";
    let second_field = "eval.second.judge.validation_set";
    assert_eq!(fields(sound(), sound()), [""; 0]);
    assert_eq!(fields(sound(), faulty()), [second_field]);
    assert_eq!(fields(faulty(), sound()), [first_field]);
    assert_eq!(fields(faulty(), faulty()), [first_field, second_field]);
}

#[test]
fn a_set_is_checked_beside_a_fault_in_what_does_not_change_its_verdicts() {
    let faulty = |field: &str, value: Value| {
        let mut project = with(&[("a", graded())]);
        let eval = &mut project["eval"][0];
        match field.rsplit_once('.') {
            Some((table, name)) => eval[table][name] = value,
            None => eval["assertions"]["a"][field] = value,
        }
        project
    };
    let mut no_judge = with(&[("a", graded())]);
    no_judge["eval"][0]["roles"]
        .as_object_mut()
        .and_then(|roles| roles.remove("judge"));
    for (project, field) in [
        (faulty("judge.colour", json!("red")), "judge.colour"),
        (no_judge, "roles.judge"),
        (faulty("question", json!("")), "assertions.a.question"),
        (
            faulty("pass_verdicts", json!([])),
            "assertions.a.pass_verdicts",
        ),
    ] {
        let fields = |set: Value| {
            let found = found_with(project.clone(), DataFile::NotOpened, set);
            let mut found: Vec<_> = found
                .into_iter()
                .filter(|(field, _)| !field.is_empty())
                .collect();
            found.sort();
            found
        };
        let only = fields(sound());
        assert_eq!(only.len(), 1, "{only:?}");
        assert_eq!(only[0].0, field);
        let mut both = vec![only[0].clone(), (FIELD.to_string(), OTHER.to_string())];
        both.sort();
        assert_eq!(fields(json!([entry("second", json!("perhaps"))])), both);
    }
}

#[test]
fn an_eval_says_whether_its_validation_set_is_there_and_cannot_be_read() {
    let project = with(&[("a", graded())]);
    let is_unreadable = |project: &Value, path: &str, file: DataFile| {
        let answer = answer(project.clone(), [(path, file)]);
        let findings = answer.findings.iter();
        let on_set = findings.filter(|it| it.file == SET && it.state == State::Problem);
        let is_unreadable = answer.evals[0].has_unreadable_validation_set;
        assert_eq!(on_set.count(), usize::from(is_unreadable));
        is_unreadable
    };
    assert!(is_unreadable(&project, SET, DataFile::NotOpened));
    assert!(is_unreadable(
        &project,
        SET,
        DataFile::NotJson { line: None }
    ));
    assert!(!is_unreadable(&project, SET, DataFile::Parsed(json!([]))));
    // One that wasn't found is a problem on the field, which names the eval.
    assert!(!is_unreadable(&project, ADAPTER, DataFile::NotOpened));
    assert!(!is_unreadable(&example(), SET, DataFile::NotOpened));
    let mut private = project;
    private["eval"][0]["judge"]["validation_set"] = json!("private:Spring");
    assert!(!is_unreadable(&private, SET, DataFile::NotOpened));
}

const NO_INPUT: &str = "`inputs` has no value for something that the judge's question uses in the validation set, in: `second`. Write `inputs` in each, a table with a value for each name that stands in braces in the assertion's `question`.";

/// `graded`, with this question and these inputs.
fn asks(question: &str, inputs: Value) -> Value {
    let mut entry = graded();
    entry["question"] = json!(question);
    entry["inputs"] = inputs;
    entry
}

/// The example's cases have a planted text, and nothing says where it is.
fn with_fact(assertion: Value) -> Value {
    let mut project = with(&[("a", assertion)]);
    project["eval"][0]["planted_text"] = json!("adapter");
    project
}

/// `sound`, with these inputs in every entry.
fn sound_with(inputs: Value) -> Value {
    let mut set = sound();
    for entry in set.as_array_mut().into_iter().flatten() {
        entry["inputs"] = inputs.clone();
    }
    set
}

#[test]
fn an_entry_gives_each_input_of_the_question() {
    let one = || json!({ "fact": "case:planted" });
    let project = with_fact(asks("Is {fact} in the reply?", one()));
    let set = sound_with(json!({ "fact": "It rains." }));
    assert_eq!(found(&project, set.clone()), [""; 0]);
    let without = |inputs: Option<Value>| {
        let mut set = set.clone();
        if let Some(entry) = set[1].as_object_mut() {
            entry.remove("inputs");
            entry.extend(inputs.map(|inputs| ("inputs".to_string(), inputs)));
        }
        set
    };
    for inputs in [
        None,
        Some(json!(null)),
        Some(json!("It rains.")),
        Some(json!(["fact"])),
        Some(json!({})),
        Some(json!({ "fact": null })),
        Some(json!({ "Fact": "It rains." })),
    ] {
        assert_eq!(found(&project, without(inputs)), [NO_INPUT]);
    }
    // It may hold anything, as in a case, and others are ignored.
    for value in [json!(""), json!(7), json!(false), json!([])] {
        let inputs = json!({ "fact": value, "other": null });
        assert_eq!(found(&project, without(Some(inputs))), [""; 0]);
    }
    // Two entries share one problem.
    let mut two = without(None);
    two[2]["inputs"] = json!({});
    let both = NO_INPUT.replace("`second`", "`second`, `third`");
    assert_eq!(found(&project, two), [both]);
    // Each of two names has to be there.
    let inputs = json!({ "fact": "case:planted", "id": "case:id" });
    let asks_two = with_fact(asks("Is {fact} in {id}?", inputs));
    let sound = sound_with(json!({ "fact": "It rains.", "id": "a" }));
    assert_eq!(found(&asks_two, sound.clone()), [""; 0]);
    for name in ["fact", "id"] {
        let mut set = sound.clone();
        set[1]["inputs"][name] = json!(null);
        assert_eq!(found(&asks_two, set), [NO_INPUT]);
    }
}

#[test]
fn only_a_question_with_names_in_braces_asks_for_inputs() {
    for question in ["Is it?", "Is {} or {A b} it?"] {
        let project = with_fact(asks(question, json!({})));
        assert_eq!(found(&project, sound()), [""; 0]);
    }
    // The inputs of an own assertion are for the repository's own code.
    let mut own = own("judge");
    own["inputs"] = json!({ "fact": "case:planted" });
    assert_eq!(found(&with_fact(own.clone()), sound_own()), [""; 0]);
    // Of two judged assertions, only the entries for the one that asks.
    let project = with(&[
        ("a", own),
        (
            "b",
            asks("Is {fact} it?", json!({ "fact": "case:planted" })),
        ),
    ]);
    let (_, mut entries) = two();
    for index in [1, 3, 4] {
        entries[index]["inputs"] = json!({ "fact": "It rains." });
    }
    assert_eq!(found(&project, json!(entries)), [""; 0]);
    entries[3]["inputs"] = json!(null);
    let expected = NO_INPUT.replace("`second`", "`yes`");
    assert_eq!(found(&project, json!(entries)), [expected]);
}

#[test]
fn a_name_that_the_question_uses_by_mistake_is_not_asked_for_in_the_set() {
    let project = with_fact(asks("Is {fact} it?", json!({})));
    let found = found_with(project, DataFile::NotOpened, sound());
    let fields: Vec<_> = found.iter().map(|(field, _)| field.as_str()).collect();
    assert_eq!(fields, ["assertions.a.question", ""]);
}

#[test]
fn a_missing_input_comes_after_the_verdicts_and_before_one_that_never_appears() {
    let project = with_fact(asks("Is {fact} it?", json!({ "fact": "case:planted" })));
    let mut set = sound_with(json!({ "fact": "It rains." }));
    set[0]["verdict"] = json!("perhaps");
    set[1]["inputs"] = json!({});
    let expected = [OTHER.replace("`second`", "`first`"), NO_INPUT.to_string()];
    assert_eq!(found(&project, set.clone()), expected);
    set[0] = set[1].clone();
    set[0]["inputs"] = json!({ "fact": "It rains." });
    set[0]["id"] = json!("first");
    // `yes` never appears, and is told of once each entry is whole.
    assert_eq!(found(&project, set.clone()), [NO_INPUT]);
    set[1]["inputs"] = json!({ "fact": "It rains." });
    assert_eq!(found(&project, set), [never("`yes` of `a`")]);
}
