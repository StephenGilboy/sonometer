//! What an eval needs of its adapter. The faults have their tests where an
//! adapter is loaded, in `packages/sonometer/test/adapter.test.ts`.

mod harbour_desk;
mod the_chat;

use harbour_desk::{ADAPTER, CASES, cases, changed, definitions, eval_with, files};
use serde_json::{Value, json};
use sonometer_core::adapter::{
    AdapterNeeds, AdapterShape, FoundAdapter, JudgedAdapter, ListedFiles, OwnEntry, Seen, judged,
    needs,
};
use sonometer_core::repository::{DataFile, Folder};
use std::collections::BTreeMap;

const EVAL: &str = "the-chat/planted-text";

fn needed(changes: &[(&str, Value)], cases: Value) -> Option<AdapterNeeds> {
    let root = Folder::Open(definitions(eval_with(changes)));
    needs(&root, &files(DataFile::Parsed(cases)), EVAL)
}

fn judged_with(
    project: Value,
    files: &BTreeMap<String, DataFile>,
    adapter: &FoundAdapter,
) -> Option<JudgedAdapter> {
    judged(&Folder::Open(definitions(project)), files, EVAL, adapter)
}

fn said(changes: &[(&str, Value)], adapter: &FoundAdapter) -> Option<JudgedAdapter> {
    judged_with(
        eval_with(changes),
        &files(DataFile::Parsed(cases())),
        adapter,
    )
}

fn own(scorer: &str) -> Value {
    json!({ "use": "own", "scorer": scorer })
}

#[test]
fn the_example_needs_only_a_way_to_start() {
    let places = ["tide-table", "crane-hire", "berth-fees"];
    let needs = needed(&[], cases()).unwrap();
    assert_eq!(
        (needs.file.as_str(), needs.case_file.as_str()),
        (ADAPTER, CASES)
    );
    assert_eq!((needs.list, needs.cases.len()), (None, 6));
    assert_eq!(places.map(|id| needs.cases[id]), [0, 1, 2]);
    assert_eq!(needs.sees, Vec::<String>::new());
    assert_eq!(needs.assertions, Vec::<String>::new());
    assert_eq!(needs.parameters, BTreeMap::new());
    assert_eq!(needs.seconds, 120);
}

#[test]
fn a_control_case_is_played_and_sees_is_not_asked_about_it() {
    let control = json!([{ "cases": ["tide-table"], "kind": "named", "case": "ferry-times" }]);
    let select = json!({ "assertions": ["line-absent"], "exclude": ["ferry-times", "lost-rope"] });
    let changes = [
        ("control", control),
        ("cases.select", select),
        ("planted_text", json!("adapter")),
    ];
    let needs = needed(&changes, cases()).unwrap();
    assert_eq!(needs.cases.get("ferry-times"), Some(&5));
    assert_eq!(needs.cases.get("lost-rope"), None);
    let asked = ["tide-table", "crane-hire", "berth-fees", "night-watch"];
    assert_eq!(needs.sees, asked);
}

#[test]
fn only_what_code_or_a_judge_scores_is_looked_up_and_only_when_selected() {
    let assertions = json!({
        "line-absent": { "use": "not_contains", "inputs": { "text": "case:planted" } },
        "by-code": own("code"), "by-a-judge": own("judge"), "by-hand": own("person"),
        "not-selected": own("code"),
    });
    let selected = ["by-hand", "by-a-judge", "line-absent", "by-code", "by-code"];
    let changes = [
        ("assertions", assertions),
        ("cases.select.assertions", json!(selected)),
    ];
    let mut cases = cases();
    cases[0]["assertions"] = json!(selected.map(|name| json!({ "name": name })));
    let needs = needed(&changes, cases).unwrap();
    assert_eq!(needs.assertions, ["by-a-judge", "by-code"]);
}

#[test]
fn an_eval_that_cannot_run_has_no_needs() {
    let twice = changed(cases(), &[("1.id", json!("tide-table"))]);
    let no_id = changed(cases(), &[("1.id", Value::Null)]);
    for cases in [twice, no_id, json!({})] {
        assert_eq!(needed(&[], cases), None);
    }
    let unknown_scorer = json!({ "line-absent": { "use": "own" } });
    for change in [
        ("adapter", json!("../a.ts")),
        ("cases", json!({ "private": "ours" })),
        ("assertions", unknown_scorer),
        ("parameters", json!({ "tone": 1 })),
        ("control", json!([{ "cases": ["*"], "kind": "odd" }])),
        ("slug", json!("another")),
    ] {
        let name = change.0;
        assert_eq!(needed(&[change], cases()), None, "{name}");
    }
    assert_eq!(
        said(&[("slug", json!("another"))], &FoundAdapter::Missing),
        None
    );
}

fn shape() -> AdapterShape {
    AdapterShape {
        has_start: true,
        has_control: false,
        has_sees: true,
        seen: BTreeMap::new(),
        assertions: BTreeMap::new(),
        files: ListedFiles::Paths(Vec::new()),
    }
}

fn faults(changes: &[(&str, Value)], adapter: FoundAdapter) -> Vec<String> {
    match said(changes, &adapter) {
        Some(JudgedAdapter::Faults(faults)) => faults,
        other => unreachable!("{other:?}"),
    }
}

#[test]
fn a_long_error_is_cut_and_only_its_first_line_with_words_is_kept() {
    let said = |said: String| {
        let adapter = FoundAdapter::NotLoaded {
            said,
            has_other_syntax: false,
        };
        let fault = faults(&[], adapter).concat();
        let (_, said) = fault.split_once("Node says: `").unwrap();
        said.split_once("`. Correct").unwrap().0.to_string()
    };
    assert_eq!(said(" \n  Error: no\r\nmore".into()), "Error: no");
    assert_eq!(said("é".repeat(300)), "é".repeat(300));
    assert_eq!(said("é".repeat(301)), "é".repeat(300) + "…");
    assert_eq!(said(String::new()), "");
}

#[test]
fn with_no_validation_set_a_question_is_held_against_inputs_alone() {
    let judged = json!({
        "line-absent": { "use": "own", "scorer": "judge", "inputs": { "text": "case:planted" } },
    });
    let changes = [("assertions", judged)];
    let asks = |question: &str| {
        let entry = OwnEntry::Question(question.into());
        FoundAdapter::Loaded(AdapterShape {
            assertions: BTreeMap::from([("line-absent".into(), entry)]),
            ..shape()
        })
    };
    let answer = said(&changes, &asks("Does it say {text}?"));
    assert!(
        matches!(answer, Some(JudgedAdapter::Sound(_))),
        "{answer:?}"
    );
    assert_eq!(faults(&changes, asks("Is it {mood}?")).len(), 1);
}

#[test]
fn an_entry_is_held_against_the_question_of_its_own_assertion() {
    let judged = json!({ "use": "own", "scorer": "judge", "inputs": { "text": "case:planted" } });
    let project = eval_with(&[
        ("assertions", json!({ "kind": judged, "short": judged })),
        ("cases.select.assertions", json!(["kind", "short"])),
        ("judge", json!({ "validation_set": "evals/judge.json" })),
    ]);
    let entry = |id: &str, assertion: &str| json!({ "id": id, "shown": "Hello", "verdict": "pass", "assertion": assertion });
    let mut files = files(DataFile::Parsed(cases()));
    let entries = json!([entry("a", "kind"), entry("b", "short")]);
    files.insert("evals/judge.json".into(), DataFile::Parsed(entries));
    let asks = |question: &str| OwnEntry::Question(question.into());
    let adapter = FoundAdapter::Loaded(AdapterShape {
        assertions: BTreeMap::from([
            ("kind".into(), asks("Is it kind?")),
            ("short".into(), asks("Is it as short as {text}?")),
        ]),
        ..shape()
    });
    let answer = judged_with(project, &files, &adapter);
    let Some(JudgedAdapter::Faults(faults)) = answer else {
        unreachable!("{answer:?}")
    };
    assert_eq!(faults.len(), 1);
    assert!(
        faults[0].contains("`short`") && faults[0].contains("give: `b`."),
        "{faults:?}"
    );
}

#[test]
fn an_entry_for_a_judged_assertion_of_the_catalogue_is_not_held_against_the_adapter() {
    let graded = json!({ "use": "model_graded", "question": "Is it {text}?", "verdicts": ["yes", "no"], "pass_verdicts": ["yes"], "inputs": { "text": "case:planted" } });
    let project = eval_with(&[
        (
            "assertions",
            json!({ "graded": graded, "kind": own("judge") }),
        ),
        ("cases.select.assertions", json!(["graded", "kind"])),
        ("judge", json!({ "validation_set": "evals/judge.json" })),
    ]);
    // It lacks `text`, which `check` tells.
    let entry = json!({ "id": "a", "shown": "Hello", "verdict": "yes", "assertion": "graded" });
    let mut files = files(DataFile::Parsed(cases()));
    files.insert("evals/judge.json".into(), DataFile::Parsed(json!([entry])));
    let question = OwnEntry::Question("Is it kind?".into());
    let adapter = FoundAdapter::Loaded(AdapterShape {
        assertions: BTreeMap::from([("kind".into(), question)]),
        ..shape()
    });
    let answer = judged_with(project, &files, &adapter);
    assert!(
        matches!(answer, Some(JudgedAdapter::Sound(_))),
        "{answer:?}"
    );
}

#[test]
fn a_command_to_copy_has_a_path_with_a_space_in_quotes() {
    let not_loaded = || FoundAdapter::NotLoaded {
        said: "Error".into(),
        has_other_syntax: false,
    };
    let plain = faults(&[], not_loaded()).concat();
    assert!(
        plain.contains(&format!("`node {ADAPTER}` shows")),
        "{plain}"
    );
    let path = ".sonometer/adapters/a #1.ts";
    let odd = faults(&[("adapter", json!(path))], not_loaded()).concat();
    assert!(odd.contains(&format!("`node \"{path}\"` shows")), "{odd}");
    // In quotes, a shell would read these in its own way.
    for path in ["a$b.ts", "a`b`.ts", "a\"b.ts"] {
        let fault = faults(&[("adapter", json!(path))], not_loaded()).concat();
        assert!(fault.ends_with("`Error`. Correct the file."), "{fault}");
    }
}

#[test]
fn a_way_to_control_is_only_needed_for_a_generated_control() {
    let answer = said(&[], &FoundAdapter::Loaded(shape()));
    assert!(
        matches!(answer, Some(JudgedAdapter::Sound(_))),
        "{answer:?}"
    );
    let generated = json!([{ "cases": ["*"], "kind": "generated" }]);
    let faults = faults(&[("control", generated)], FoundAdapter::Loaded(shape()));
    assert_eq!(faults.len(), 1);
}

#[test]
fn an_adapter_is_not_judged_before_sees_was_asked_about_every_case() {
    let gave = |ids: &[&str]| {
        let text = |id: &&str| (id.to_string(), Seen::Text("a line".into()));
        AdapterShape {
            seen: ids.iter().map(text).collect(),
            ..shape()
        }
    };
    let planted = |by: &str| [("planted_text", json!(by))];
    let asked = |shape| said(&planted("adapter"), &FoundAdapter::Loaded(shape));
    let needs = needed(&planted("adapter"), cases()).unwrap().sees;
    let all: Vec<&str> = needs.iter().map(String::as_str).collect();
    let Some(JudgedAdapter::Sound(texts)) = asked(gave(&all)) else {
        unreachable!("nothing is wrong")
    };
    assert_eq!(texts.by_case.len(), all.len());
    assert_eq!(asked(gave(&all[1..])), None);
    // After one that took too long, no other is asked.
    let mut late = gave(&[]);
    late.seen.insert(all[0].into(), Seen::TooLong);
    assert!(matches!(asked(late), Some(JudgedAdapter::Faults(faults)) if faults.len() == 1));
    // Without `sees` that is what is wrong.
    let without = AdapterShape {
        has_sees: false,
        ..shape()
    };
    assert!(matches!(asked(without), Some(JudgedAdapter::Faults(faults)) if faults.len() == 1));
}
