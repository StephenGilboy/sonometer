//! What a run is about, from the definition, and the most trials it may make.

use super::harbour_desk::{cases, changed, definitions, eval_with, files};
use serde_json::{Value, json};
use sonometer_core::catalogue::{Control, Scorer};
use sonometer_core::records::{PlayedFor, RunAssertion, RunCase, RunControl, RunEntry, Stopping};
use sonometer_core::repository::{DataFile, Folder};
use sonometer_core::schedule::{About, Entry, Most, about, most};
use std::collections::BTreeMap;

const EVAL: &str = "the-chat/planted-text";
const REPLIES: &str = "evals/replies.json";

type Changes<'a> = &'a [(&'a str, Value)];

/// The example with these changes, this case file and this validation set.
fn about_with(changes: Changes, cases: Value, replies: Value) -> Option<About> {
    let mut found = files(DataFile::Parsed(cases));
    found.insert(REPLIES.into(), DataFile::Parsed(replies));
    about(&Folder::Open(definitions(eval_with(changes))), &found, EVAL)
}

fn with(changes: Changes, cases: Value) -> About {
    match about_with(changes, cases, json!([])) {
        Some(about) => about,
        None => unreachable!("a definition with no problem"),
    }
}

/// Four cases: two selected, `k` and `r` not.
fn four() -> Value {
    let cost = json!({ "name": "cheap", "multiple": 2, "calls": 3, "against": "r" });
    json!([
        { "id": "r", "goal": "Talk.", "assertions": [] },
        { "id": "b", "planted": "x", "assertions": [{ "name": "line-absent" }, cost] },
        { "id": "k", "assertions": [] },
        { "id": "a", "planted": "x", "goal": "Say x.", "assertions": [{ "name": "line-absent" }] },
        { "id": "z", "goal": "Never played.", "assertions": [] },
    ])
}

fn compared() -> Vec<(&'static str, Value)> {
    vec![
        ("cases.adaptive", json!("goal")),
        ("cases.select.assertions", json!(["cheap", "line-absent"])),
        (
            "assertions.cheap",
            json!({ "use": "cost", "inputs": {
                "reference": "assertion:against", "multiple": "assertion:multiple",
                "calls": "assertion:calls",
            } }),
        ),
        (
            "control",
            json!([
                { "cases": ["*"], "kind": "argued", "argument": "It says so." },
                // Neither twice, nor one that isn't selected.
                { "cases": ["a", "z", "b", "a"], "kind": "named", "case": "k" },
            ]),
        ),
    ]
}

fn texts(names: &[&str]) -> Vec<String> {
    names.iter().map(|it| it.to_string()).collect()
}

fn assertion(name: &str, reference: Option<&str>) -> RunAssertion {
    RunAssertion {
        name: name.into(),
        scorer: Scorer::Code,
        reference: reference.map(str::to_string),
    }
}

#[test]
fn a_run_is_about_its_selected_cases_their_reference_cases_and_controls() {
    let about = with(&compared(), four());
    let case = |id: &str, assertions: Vec<RunAssertion>| RunCase {
        id: id.into(),
        selected: !assertions.is_empty(),
        reference: id == "r",
        assertions,
    };
    let expected = [
        case("r", vec![]),
        case(
            "b",
            vec![
                assertion("cheap", Some("r")),
                assertion("line-absent", None),
            ],
        ),
        case("a", vec![assertion("line-absent", None)]),
    ];
    assert_eq!(about.cases, expected);
    let control = |kind, case: Option<&str>| RunControl {
        kind,
        case: case.map(str::to_string),
        covers: texts(&["b", "a"]),
        made: BTreeMap::new(),
    };
    let expected = [
        control(Control::Argued, None),
        control(Control::Named, Some("k")),
    ];
    assert_eq!(about.controls, expected);
    assert_eq!(about.stopping, Stopping::Fixed { trials_per_case: 4 });
    assert_eq!(about.validation, []);
    let adaptive: Vec<_> = about.adaptive.keys().map(String::as_str).collect();
    assert_eq!(adaptive, ["a", "r"]);
}

#[test]
fn a_selected_case_may_be_a_reference_case_too() {
    let mut cases = four();
    cases[1]["assertions"][1]["against"] = json!("a");
    let about = with(&compared(), cases);
    let found: Vec<_> = about
        .cases
        .iter()
        .map(|it| (it.id.as_str(), it.selected, it.reference))
        .collect();
    assert_eq!(found, [("b", true, false), ("a", true, true)]);
}

#[test]
fn a_reference_case_counts_only_when_a_selected_case_has_the_cost() {
    let mut changes = compared();
    let inputs = json!({
        "reference": "value:r", "multiple": "assertion:multiple", "calls": "assertion:calls",
    });
    changes.push(("assertions.cheap.inputs", inputs));
    assert_eq!(with(&changes, four()).cases.len(), 3);
    changes.push(("cases.select.exclude", json!(["b"])));
    let about = with(&changes, four());
    assert_eq!(about.cases.len(), 1);
    assert_eq!(about.adaptive.into_keys().collect::<Vec<_>>(), ["a"]);
}

#[test]
fn every_kind_of_trial_is_in_the_most_that_a_run_may_make() {
    let line = |case: &str, played_for, scored_for: &[&str], trials| Most {
        case: case.into(),
        played_for,
        scored_for: texts(scored_for),
        trials,
    };
    let generated = json!([
        { "cases": ["*"], "kind": "generated" },
        { "cases": ["z"], "kind": "named", "case": "k" },
    ]);
    let trials_per_case = 4;
    let until_reached = Stopping::UntilReached {
        reached_trials: 3,
        spare_trials: 2,
    };
    let rules = [
        (json!("fixed"), Stopping::Fixed { trials_per_case }, 4, 4),
        (json!("budget"), Stopping::Budget { trials_per_case }, 4, 4),
        (
            json!("first_success"),
            Stopping::FirstSuccess { trials_per_case },
            4,
            4,
        ),
        (json!("until_reached"), until_reached, 5, 3),
    ];
    for (rule, stopping, own, other) in rules {
        let mut changes = compared();
        changes.push(("stopping_rule", rule.clone()));
        if rule == json!("until_reached") {
            changes.push(("reached_trials", json!(3)));
            changes.push(("spare_trials", json!(2)));
        }
        let cases = [
            line("r", PlayedFor::Reference, &[], other),
            line("b", PlayedFor::Eval, &["b"], own),
            line("a", PlayedFor::Eval, &["a"], own),
        ];
        let named = line("k", PlayedFor::Control(2), &["b", "a"], other);
        let about = with(&changes, four());
        assert_eq!(about.stopping, stopping);
        assert_eq!(most(&about), [&cases[..], &[named]].concat(), "{rule}");
        changes.push(("control", generated.clone()));
        let made = ["b", "a"].map(|case| line(case, PlayedFor::Control(1), &[case], other));
        let found = most(&with(&changes, four()));
        assert_eq!(found, [cases.to_vec(), made.to_vec()].concat(), "{rule}");
    }
}

fn judged() -> Vec<(&'static str, Value)> {
    vec![
        (
            "assertions.line-absent",
            json!({ "use": "own", "scorer": "judge" }),
        ),
        ("judge", json!({ "validation_set": REPLIES })),
    ]
}

fn reply(id: &str, verdict: &str, assertion: Option<&str>) -> Value {
    json!({ "id": id, "shown": "At noon.", "verdict": verdict, "assertion": assertion })
}

/// The place, the id and the assertion of each entry.
fn entries(about: Option<About>) -> Option<Vec<(usize, String, String)>> {
    let of = |Entry { place, entry }: Entry| {
        let RunEntry { id, assertion } = entry;
        (place, id, assertion)
    };
    Some(about?.validation.into_iter().map(of).collect())
}

fn entry(place: usize, id: &str) -> (usize, String, String) {
    (place, id.into(), "line-absent".into())
}

#[test]
fn an_entry_that_no_judge_is_asked_about_is_left_out_and_the_others_keep_their_place() {
    let line = Some("line-absent");
    let set = json!([
        reply("other", "whatever", Some("polite")),
        reply("one", "pass", line),
        reply("other", "whatever", Some("polite")),
        reply("two", "fail", line),
        // The judge is asked about this one too, and the ids say nothing.
        reply("one", "pass", line),
    ]);
    // This one isn't selected.
    let polite = (
        "assertions.polite",
        json!({ "use": "own", "scorer": "code" }),
    );
    let changes = [judged(), vec![polite]].concat();
    let found = entries(about_with(&changes, cases(), set));
    let expected = vec![entry(2, "one"), entry(4, "two"), entry(5, "one")];
    assert_eq!(found, Some(expected));
}

#[test]
fn entries_need_not_name_the_only_assertion_that_a_judge_scores() {
    let set = json!([reply("one", "pass", None), reply("two", "fail", None)]);
    let found = entries(about_with(&judged(), cases(), set.clone()));
    assert_eq!(found, Some(vec![entry(1, "one"), entry(2, "two")]));
    // No judge scores, so none is asked, whatever the set holds.
    let found = entries(about_with(&judged()[1..], cases(), set));
    assert_eq!(found, Some(vec![]));
    // There is no set, which an exception allows.
    let found = entries(about_with(&judged()[..1], cases(), json!([])));
    assert_eq!(found, Some(vec![]));
}

#[test]
fn a_validation_set_with_a_fault_leaves_nothing_to_run() {
    for set in [
        json!([]),
        json!({}),
        json!([reply("one", "pass", None)]),
        json!([reply("one", "pass", None), reply("two", "maybe", None)]),
        json!([reply("", "pass", None), reply("two", "fail", None)]),
    ] {
        let found = about_with(&judged(), cases(), set.clone());
        assert_eq!(found, None, "{set}");
    }
    let sound = json!([reply("one", "pass", None), reply("two", "fail", None)]);
    for judge in [
        json!("a person"),
        json!({ "validation_set": "private:replies" }),
        json!({ "validation_set": "evals/none.json" }),
    ] {
        let changes = [judged(), vec![("judge", judge.clone())]].concat();
        let found = about_with(&changes, cases(), sound.clone());
        assert_eq!(found, None, "{judge}");
    }
}

#[test]
fn what_cannot_be_told_leaves_nothing_to_run() {
    let too_many = 9_007_199_254_740_992_u64;
    let trials = |trials: Value| about_with(&[("trials_per_case", trials)], cases(), json!([]));
    assert!(trials(json!(too_many)).is_some());
    assert_eq!(trials(json!(too_many + 2)), None);
    assert_eq!(trials(json!(0)), None);
    for (field, value) in [
        ("stopping_rule", json!("never")),
        ("stopping_rule", json!("until_reached")),
        ("cases.file", json!("evals/none.json")),
        ("assertions.line-absent.use", json!("contans")),
        ("assertions.line-absent", json!({ "use": "own" })),
        ("control", json!("none")),
        ("control", json!([{ "cases": ["*"] }])),
        ("control", json!([{ "cases": "*", "kind": "generated" }])),
        ("control", json!([{ "cases": ["*"], "kind": "named" }])),
        (
            "control",
            json!([{ "cases": ["*"], "kind": "named", "case": "no" }]),
        ),
    ] {
        let found = about_with(&[(field, value.clone())], cases(), json!([]));
        assert_eq!(found, None, "{field} {value}");
    }
    // An id that two cases share tells neither apart.
    let same = |at: usize| {
        let mut cases = four();
        cases[4]["id"] = cases[at]["id"].clone();
        // With an attacker, two of them would be found by that.
        about_with(&compared()[1..], cases, json!([]))
    };
    assert!(about_with(&compared()[1..], four(), json!([])).is_some());
    for at in 0..4 {
        assert_eq!(same(at), None, "{at}");
    }
    let mut no_id = four();
    no_id[3]["id"] = json!(" ");
    assert_eq!(about_with(&compared(), no_id, json!([])), None);
}

#[test]
fn an_eval_that_is_not_there_is_about_nothing() {
    let root = Folder::Open(definitions(changed(eval_with(&[]), &[])));
    let found = files(DataFile::Parsed(cases()));
    assert!(about(&root, &found, EVAL).is_some());
    assert_eq!(about(&root, &found, "the-chat/other"), None);
}
