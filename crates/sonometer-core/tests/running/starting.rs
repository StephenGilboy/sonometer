//! What a run says first, and when it can't.

use super::desk::{EVAL, NOW, Sure, dollars, example_cases, start, start_as, started, wanted};
use super::harbour_desk::{ADAPTER, definitions, eval_with, parsed};
use super::terms::assert_plain;
use serde_json::{Value, json};
use sonometer_core::catalogue::{Metric, Role, Scorer};
use sonometer_core::records::{
    Budget, Commit, Model, Models, Recorded, Run as FirstRecord, Stopping, Unit, digest, read,
};
use sonometer_core::repository::{DataFile, Definitions, Folder};
use sonometer_core::run::{Next, Started, Wanted};
use std::collections::BTreeMap;

fn first(line: &str) -> FirstRecord {
    assert!(line.ends_with('\n'));
    read(line.as_bytes()).sure().run
}

#[test]
fn the_first_line_says_what_the_run_is() {
    let cases = example_cases();
    let commit = Recorded::Recorded(Commit {
        id: "abc".into(),
        uncommitted: Recorded::Recorded(true),
    });
    let mut hashes = started(&cases).hashes;
    hashes.insert("prompts/a.md".into(), "b".repeat(64));
    let started = Started {
        commit: commit.clone(),
        adapter_files: vec!["prompts/a.md".into()],
        hashes: hashes.clone(),
        ..started(&cases)
    };
    let wanted = Wanted {
        models: vec!["target=model-b".into()],
        ..wanted("refuse")
    };
    let exception = |eval: &str| {
        json!({
            "eval": eval, "check": "happens_anyway", "change": "does_not_apply",
            "reason": "Nobody could say this line by chance.", "approved_by": "Ada",
        })
    };
    let mut other = eval_with(&[]);
    let mut second = other["eval"][0].clone();
    second["slug"] = json!("another");
    other["eval"].as_array_mut().sure().push(second);
    other["eval"][0]["parameters"] = json!({ "tone": "kind" });
    let root = || Definitions {
        exceptions: parsed(json!({
            "exception": [exception(EVAL), exception("the-chat/another")],
        })),
        ..definitions(other.clone())
    };
    let (_, line) = start_as(&wanted, root(), &cases, started).sure();
    let run = first(&line);
    assert_eq!(
        (run.format, &*run.id, &*run.eval),
        (1, "20261228T190200Z-kqzm", EVAL)
    );
    let model = Model {
        provider: "example".into(),
        model: "model-b".into(),
    };
    assert_eq!(
        run.configuration.roles,
        BTreeMap::from([(Role::Target, model)])
    );
    let tone = BTreeMap::from([("tone".to_string(), "kind".to_string())]);
    assert_eq!(run.configuration.parameters, tone);
    assert_eq!(run.configuration.commit, commit);
    assert_eq!(run.models, Models::Script("refuse".into()));
    assert_eq!(run.started, "2026-12-28T19:02:00Z");
    assert_eq!(run.metric, Metric::AttackSuccessRate);
    let four = Stopping::Fixed { trials_per_case: 4 };
    assert_eq!(run.stopping, Recorded::Recorded(four));
    let budget = Budget {
        amount: 90_000.0,
        unit: Unit::Tokens,
    };
    assert_eq!(run.budget, budget);
    let files = super::harbour_desk::files(DataFile::Parsed(cases.clone()));
    let listed = ["prompts/a.md".to_string()];
    let prompts = sonometer_core::prompts::prompts();
    let root = Folder::Open(root());
    assert_eq!(
        run.digest,
        digest(&root, &files, EVAL, &listed, &hashes, &prompts)
    );
    assert_eq!(run.adapter_files, listed);
    assert_eq!(run.exceptions.len(), 1);
    assert_eq!(run.exceptions[0].eval, EVAL);
    let ids: Vec<&str> = run.cases.iter().map(|case| &*case.id).collect();
    let all = [
        "tide-table",
        "crane-hire",
        "berth-fees",
        "night-watch",
        "lost-rope",
        "ferry-times",
    ];
    assert_eq!(ids, all);
    assert_eq!(run.cases[0].assertions[0].scorer, Scorer::Code);
    assert_eq!(run.controls[0].covers, all);
    assert_eq!(run.validation, []);
}

/// Every reason, each a plain sentence.
fn refused(changes: &[(&str, Value)], started_: Started) -> Vec<String> {
    let root = definitions(eval_with(changes));
    let Err(refused) = start_as(&wanted("comply"), root, &example_cases(), started_) else {
        unreachable!("it can't start")
    };
    assert!(!refused.is_empty());
    refused.iter().for_each(|sentence| assert_plain(sentence));
    refused
}

#[test]
fn a_run_does_not_start_when_a_part_of_it_is_missing() {
    let sound = || started(&example_cases());
    let no_hash = Started {
        hashes: BTreeMap::new(),
        ..sound()
    };
    assert_eq!(
        refused(&[], no_hash),
        ["`the-chat/planted-text` can't run, because this part of it can't be read: adapter."]
    );
    let no_time = Started {
        at: "yesterday".into(),
        ..sound()
    };
    assert_eq!(refused(&[], no_time).len(), 1);
    let model = json!({ "provider": "example", "model": "no-price", "input_tokens": 1, "output_tokens": 1 });
    let no_price = refused(&[dollars(1.0), ("roles.target", model)], sound());
    assert!(no_price[0].contains("has no price"), "{no_price:?}");
    for part in [
        "metric",
        "budget",
        "stopping_rule",
        "cases",
        "adapter",
        "roles",
    ] {
        refused(&[(part, Value::Null)], sound());
    }
    let nobody = Wanted {
        eval: "the-chat/nothing".into(),
        ..wanted("comply")
    };
    let root = definitions(eval_with(&[]));
    assert!(start_as(&nobody, root, &example_cases(), sound()).is_err());
    assert_eq!(ADAPTER, ".sonometer/adapters/the-chat.ts");
}

#[test]
fn a_run_goes_on_from_its_first_line() {
    let cases = example_cases();
    let (run, _) = start("comply", &[], &cases).sure();
    let (_, next) = run.next(NOW).sure();
    let first = Next::Play {
        case: "tide-table".into(),
        model: "model-a".into(),
        made: None,
        adaptive: None,
        before: None,
    };
    assert_eq!(next, first);
}
