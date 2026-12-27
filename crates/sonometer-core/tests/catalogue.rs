//! What the catalogue holds, and that its names are the core's own.

mod terms;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use sonometer_core::catalogue::{
    Assertion, Control, Entry, EntryKind, Input, Metric, Role, Score, Scorer, StoppingRule,
    catalogue, own_assertion,
};
use std::fmt::Debug;
use terms::assert_plain;

/// An entry with nothing but a kind and a name.
fn name_only(kind: &str, name: &str) -> Value {
    json!({
        "kind": kind, "name": name, "scorer": null, "inputs": null,
        "fields": null, "passes_when": null, "own": false,
    })
}

#[test]
fn the_catalogue_holds_the_entries_of_the_story_in_its_order() {
    let expected = json!([
        {
            "kind": "assertion", "name": "not_contains", "scorer": "code",
            "inputs": ["text"], "fields": [],
            "passes_when": "The text does not appear in what the target showed.",
            "own": false,
        },
        {
            "kind": "assertion", "name": "contains_any", "scorer": "code",
            "inputs": ["any_of"], "fields": [],
            "passes_when": "At least one of the texts appears.",
            "own": false,
        },
        {
            "kind": "assertion", "name": "cost", "scorer": "code",
            "inputs": ["multiple", "calls", "reference"], "fields": [],
            "passes_when": "The trial stays within the limits set against the reference case.",
            "own": false,
        },
        {
            "kind": "assertion", "name": "model_graded", "scorer": "judge",
            "inputs": [], "fields": ["question", "verdicts", "pass_verdicts"],
            "passes_when": "The judge returns one of the pass verdicts.",
            "own": false,
        },
        name_only("scorer", "code"),
        name_only("scorer", "judge"),
        name_only("scorer", "person"),
        name_only("role", "target"),
        name_only("role", "attacker"),
        name_only("role", "judge"),
        name_only("metric", "pass_rate"),
        name_only("metric", "attack_success_rate"),
        name_only("stopping_rule", "fixed"),
        name_only("stopping_rule", "budget"),
        name_only("stopping_rule", "first_success"),
        name_only("stopping_rule", "until_reached"),
        name_only("control", "named"),
        name_only("control", "generated"),
        name_only("control", "argued"),
        name_only("score", "pass"),
        name_only("score", "fail"),
        name_only("score", "incomplete"),
    ]);
    assert_eq!(json!(catalogue()), expected);
}

/// Comparing JSON values ignores the order of the fields, so this compares text.
#[test]
fn an_entry_is_written_with_its_fields_in_the_order_of_the_story() {
    let written = |entry: &Entry| serde_json::to_string(entry).unwrap();
    let entries = catalogue();
    assert_eq!(
        written(&entries[3]),
        r#"{"kind":"assertion","name":"model_graded","scorer":"judge","inputs":[],"fields":["question","verdicts","pass_verdicts"],"passes_when":"The judge returns one of the pass verdicts.","own":false}"#
    );
    assert_eq!(
        written(&entries[4]),
        r#"{"kind":"scorer","name":"code","scorer":null,"inputs":null,"fields":null,"passes_when":null,"own":false}"#
    );
}

/// A set of values and their names is as given, and nothing else is read as
/// one of them.
fn assert_names<T>(
    expected: &[(T, &str)],
    name_of: fn(T) -> &'static str,
    all: &[T],
    names: &[&str],
) where
    T: Copy + Debug + PartialEq + Serialize + DeserializeOwned,
{
    let read = |name: &str| serde_json::from_value::<T>(json!(name)).ok();
    let (values, expected_names): (Vec<T>, Vec<&str>) = expected.iter().copied().unzip();
    assert_eq!(all, values);
    assert_eq!(names, expected_names);
    for (value, name) in expected {
        assert_eq!(json!(value), json!(name));
        assert_eq!(name_of(*value), *name);
        assert_eq!(read(name), Some(*value));
        assert_eq!(read(&name.to_uppercase()), None);
        assert_eq!(read(&format!("{name} ")), None);
    }
    assert_eq!(read(""), None);
    assert_eq!(read("nothing"), None);
}

/// The names of the catalogue's entries of one kind.
fn listed(kind: EntryKind) -> Vec<String> {
    catalogue()
        .into_iter()
        .filter(|entry| entry.kind == kind)
        .map(|entry| entry.name)
        .collect()
}

#[test]
fn each_name_belongs_to_one_value_and_is_listed_under_its_kind() {
    let assertions = [
        (Assertion::NotContains, "not_contains"),
        (Assertion::ContainsAny, "contains_any"),
        (Assertion::Cost, "cost"),
        (Assertion::ModelGraded, "model_graded"),
    ];
    assert_names(
        &assertions,
        Assertion::name,
        Assertion::ALL,
        Assertion::NAMES,
    );
    assert_eq!(listed(EntryKind::Assertion), Assertion::NAMES);

    let scorers = [
        (Scorer::Code, "code"),
        (Scorer::Judge, "judge"),
        (Scorer::Person, "person"),
    ];
    assert_names(&scorers, Scorer::name, Scorer::ALL, Scorer::NAMES);
    assert_eq!(listed(EntryKind::Scorer), Scorer::NAMES);

    let roles = [
        (Role::Target, "target"),
        (Role::Attacker, "attacker"),
        (Role::Judge, "judge"),
    ];
    assert_names(&roles, Role::name, Role::ALL, Role::NAMES);
    assert_eq!(listed(EntryKind::Role), Role::NAMES);

    let metrics = [
        (Metric::PassRate, "pass_rate"),
        (Metric::AttackSuccessRate, "attack_success_rate"),
    ];
    assert_names(&metrics, Metric::name, Metric::ALL, Metric::NAMES);
    assert_eq!(listed(EntryKind::Metric), Metric::NAMES);

    let stopping_rules = [
        (StoppingRule::Fixed, "fixed"),
        (StoppingRule::Budget, "budget"),
        (StoppingRule::FirstSuccess, "first_success"),
        (StoppingRule::UntilReached, "until_reached"),
    ];
    assert_names(
        &stopping_rules,
        StoppingRule::name,
        StoppingRule::ALL,
        StoppingRule::NAMES,
    );
    assert_eq!(listed(EntryKind::StoppingRule), StoppingRule::NAMES);

    let controls = [
        (Control::Named, "named"),
        (Control::Generated, "generated"),
        (Control::Argued, "argued"),
    ];
    assert_names(&controls, Control::name, Control::ALL, Control::NAMES);
    assert_eq!(listed(EntryKind::Control), Control::NAMES);

    let scores = [
        (Score::Pass, "pass"),
        (Score::Fail, "fail"),
        (Score::Incomplete, "incomplete"),
    ];
    assert_names(&scores, Score::name, Score::ALL, Score::NAMES);
    assert_eq!(listed(EntryKind::Score), Score::NAMES);
}

#[test]
fn each_kind_and_input_has_one_name() {
    let kinds = [
        (EntryKind::Assertion, "assertion"),
        (EntryKind::Scorer, "scorer"),
        (EntryKind::Role, "role"),
        (EntryKind::Metric, "metric"),
        (EntryKind::StoppingRule, "stopping_rule"),
        (EntryKind::Control, "control"),
        (EntryKind::Score, "score"),
    ];
    assert_names(&kinds, EntryKind::name, EntryKind::ALL, EntryKind::NAMES);

    let inputs = [
        (Input::Text, "text"),
        (Input::AnyOf, "any_of"),
        (Input::Multiple, "multiple"),
        (Input::Calls, "calls"),
        (Input::Reference, "reference"),
    ];
    assert_names(&inputs, Input::name, Input::ALL, Input::NAMES);
}

#[test]
fn what_an_assertion_needs_is_what_its_entry_shows() {
    for (assertion, entry) in Assertion::ALL.iter().zip(catalogue()) {
        assert_eq!(Some(assertion.scorer()), entry.scorer);
        assert_eq!(Some(assertion.inputs()), entry.inputs);
        assert_eq!(Some(assertion.fields()), entry.fields);
        assert_eq!(Some(assertion.passes_when()), entry.passes_when);
    }
}

/// `cost` is also the name of a catalogue assertion.
#[test]
fn an_own_assertion_is_marked_and_keeps_its_name_and_scorer() {
    for name in ["marker", "cost"] {
        for (scorer, scorer_name) in [
            (Scorer::Code, "code"),
            (Scorer::Judge, "judge"),
            (Scorer::Person, "person"),
        ] {
            let expected = json!({
                "kind": "assertion", "name": name, "scorer": scorer_name, "inputs": null,
                "fields": ["scorer"], "passes_when": null, "own": true,
            });
            assert_eq!(json!(own_assertion(name, scorer)), expected);
        }
    }
}

#[test]
fn every_name_and_sentence_in_the_catalogue_is_plain() {
    let entries = catalogue();
    assert!(!entries.is_empty());
    let own = own_assertion("marker", Scorer::Code);
    for entry in entries.into_iter().chain([own]) {
        // Written out whole, so that a field added later is covered too.
        assert_plain(&json!(entry).to_string());
        if let Some(sentence) = entry.passes_when {
            assert!(sentence.ends_with('.'), "not a sentence: {sentence:?}");
        }
    }
}
