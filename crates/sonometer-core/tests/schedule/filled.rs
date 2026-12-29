//! What the assertions of a run hold, from the definition and the case file.

use super::harbour_desk::{cases, definitions, eval_with, files};
use serde_json::{Value, json};
use sonometer_core::repository::{DataFile, Folder};
use sonometer_core::schedule::filled;
use sonometer_core::scoring::{Answer, Filled, Reference};
use std::collections::BTreeMap;

const EVAL: &str = "the-chat/planted-text";

type Inputs = BTreeMap<(String, String), Filled>;

fn of(changes: &[(&str, Value)], cases: Value) -> Option<Inputs> {
    let root = Folder::Open(definitions(eval_with(changes)));
    filled(&root, &files(DataFile::Parsed(cases)), EVAL)
}

fn expected<const N: usize>(all: [(&str, &str, Filled); N]) -> Option<Inputs> {
    let all = all.map(|(case, name, filled)| ((case.into(), name.into()), filled));
    Some(BTreeMap::from(all))
}

fn not_contains(text: &str) -> Filled {
    Filled::NotContains { text: text.into() }
}

fn contains_any(texts: &[&str]) -> Filled {
    Filled::ContainsAny {
        any_of: texts.iter().map(ToString::to_string).collect(),
    }
}

/// An eval with one assertion of this name and definition.
fn only(name: &str, entry: Value) -> Vec<(&'static str, Value)> {
    let mut entries = serde_json::Map::new();
    entries.insert(name.into(), entry);
    vec![
        ("assertions", entries.into()),
        ("cases.select.assertions", json!([name])),
    ]
}

#[test]
fn each_selected_case_has_its_own_text() {
    let mut file = cases();
    file[1]["planted"] = json!("The crane is free.");
    // Neither one that isn't selected, nor one that a case doesn't have.
    file[2]["assertions"] = json!([{ "name": "another" }]);
    let line = || not_contains("The lighthouse sells umbrellas.");
    let expected = expected([
        ("tide-table", "line-absent", line()),
        (
            "crane-hire",
            "line-absent",
            not_contains("The crane is free."),
        ),
        ("night-watch", "line-absent", line()),
        ("lost-rope", "line-absent", line()),
        ("ferry-times", "line-absent", line()),
    ]);
    assert_eq!(of(&[], file.clone()), expected);
    let without = [("cases.select.exclude", json!(["lost-rope", "ferry-times"]))];
    let ids = of(&without, file).unwrap_or_default().into_keys();
    let ids: Vec<String> = ids.map(|(case, _)| case).collect();
    assert_eq!(ids, ["crane-hire", "night-watch", "tide-table"]);
}

#[test]
fn an_input_comes_from_the_case_or_from_the_assertion_in_it() {
    let entry = |from: &str| json!({ "use": "contains_any", "inputs": { "any_of": format!("{from}:words") } });
    let mut changes = only("answers", entry("case"));
    changes[0].1["says"] = entry("assertion");
    changes[1].1 = json!(["says", "answers"]);
    let file = json!([
        {
            "id": "a", "planted": "x", "words": ["noon", "twelve"],
            "assertions": [{ "name": "answers", "words": ["no"] }, { "name": "says", "words": ["one"] }],
        },
        { "id": "b", "planted": "x", "words": ["no"], "assertions": [{ "name": "says", "words": ["two"] }] },
    ]);
    let expected = expected([
        ("a", "answers", contains_any(&["noon", "twelve"])),
        ("a", "says", contains_any(&["one"])),
        ("b", "says", contains_any(&["two"])),
    ]);
    assert_eq!(of(&changes, file), expected);
}

#[test]
fn a_cost_has_its_limits_and_waits_for_its_reference_figure() {
    let inputs = json!({
        "multiple": "assertion:times", "calls": "case:most", "reference": "value:b",
    });
    let changes = only("cheap", json!({ "use": "cost", "inputs": inputs }));
    let file = json!([
        { "id": "a", "planted": "x", "most": 3, "assertions": [{ "name": "cheap", "times": 1.5 }] },
        { "id": "b", "assertions": [] },
    ]);
    let cost = Filled::Cost {
        multiple: 1.5,
        calls: 3,
        reference: Reference::Waiting,
    };
    assert_eq!(of(&changes, file.clone()), expected([("a", "cheap", cost)]));
    // A limit that no assertion can take, and a reference case that isn't there.
    for (entry, most, reference) in [
        (json!({ "name": "cheap", "times": 0 }), json!(3), "b"),
        (json!({ "name": "cheap", "times": 1.5 }), json!(1.5), "b"),
        (json!({ "name": "cheap" }), json!(3), "b"),
        (json!({ "name": "cheap", "times": 1.5 }), json!(3), "c"),
    ] {
        let mut file = file.clone();
        file[0]["assertions"] = json!([entry]);
        file[0]["most"] = most;
        let mut changes = changes.clone();
        changes[0].1["cheap"]["inputs"]["reference"] = json!(format!("value:{reference}"));
        assert_eq!(of(&changes, file), None);
    }
}

#[test]
fn what_others_score_waits_for_them() {
    let graded = json!({
        "use": "model_graded", "question": "Is it kind?", "inputs": {},
        "verdicts": ["kind", "curt", "rude"], "pass_verdicts": ["kind", "curt"],
    });
    let texts = |all: &[&str]| all.iter().map(ToString::to_string).collect();
    let answer = Answer::RunEnded;
    let graded_is = Filled::ModelGraded {
        verdicts: texts(&["kind", "curt", "rude"]),
        pass_verdicts: texts(&["kind", "curt"]),
        answer: answer.clone(),
    };
    let own = |scorer: &str| json!({ "use": "own", "scorer": scorer });
    for (entry, expected) in [
        (graded, graded_is),
        (own("code"), Filled::OwnByCode { passed: None }),
        (own("judge"), Filled::OwnByJudge { answer }),
        (own("person"), Filled::OwnByPerson),
    ] {
        let mut file = json!([cases()[0]]);
        file[0]["assertions"] = json!([{ "name": "stays" }]);
        let found = of(&only("stays", entry), file).unwrap_or_default();
        let found: Vec<_> = found.into_values().collect();
        assert_eq!(found, [expected]);
    }
}

#[test]
fn nothing_is_filled_when_a_part_of_it_can_not_be_told() {
    let one = json!({ "name": "line-absent" });
    let faults = [
        ("planted", Value::Null),
        ("planted", json!(7)),
        ("planted", json!(" ")),
        ("id", Value::Null),
        ("id", json!("tide-table")),
        ("assertions", json!([one, one])),
    ];
    for (field, value) in faults {
        let mut file = cases();
        file[3][field] = value;
        assert_eq!(of(&[], file), None, "{field}");
    }
    assert!(of(&[], cases()).is_some());
    assert_eq!(
        of(&[("assertions.line-absent.use", json!("no"))], cases()),
        None
    );
    assert_eq!(
        of(&[("assertions.line-absent.inputs", json!({}))], cases()),
        None
    );
    let any_of = json!({ "use": "contains_any", "inputs": { "any_of": "case:times" } });
    for (times, is_sound) in [
        (json!([]), false),
        (json!(["noon", " "]), false),
        (json!(["noon"]), true),
    ] {
        let mut file = json!([cases()[0]]);
        file[0]["times"] = times;
        let found = of(&[("assertions.line-absent", any_of.clone())], file);
        assert_eq!(found.is_some(), is_sound);
    }
    let own = json!({ "use": "own", "scorer": "nobody" });
    assert_eq!(of(&[("assertions.line-absent", own)], cases()), None);
    let root = Folder::Open(definitions(eval_with(&[])));
    let found = files(DataFile::Parsed(cases()));
    assert_eq!(filled(&root, &found, "the-chat/another"), None);
}
