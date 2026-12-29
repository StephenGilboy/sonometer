//! An eval's status, and the run that it comes from.

use super::checks::changed;
use super::report::{EVAL, Now, assert_sentence, eval_now, now, of_cases, sound};
use serde_json::json;
use sonometer_core::answer::Standing;
use sonometer_core::answer::Status::{self, CantConclude, LeanOnIt, NotRunYet, ReadWithCare};
use sonometer_core::catalogue::Role;
use sonometer_core::records::Recorded::Recorded;
use sonometer_core::records::*;

/// A run with another id and start, and this change.
fn at(records: Records, id: &str, started: &str, change: impl FnOnce(&mut Run)) -> Records {
    changed(records, |it| {
        it.run.id = id.into();
        it.run.started = format!("2026-12-28T{started}:00Z");
        change(&mut it.run);
    })
}

fn same(_: &mut Run) {}

fn with_model(model: &'static str) -> impl Fn(&mut Run) {
    move |run| {
        let roles = run.configuration.roles.values_mut();
        roles.for_each(|it| it.model = model.into());
    }
}

/// What is said of these runs, whichever order they come in.
fn standing_in(now: &Now, runs: &[Records], unreadable: &[&str]) -> Standing {
    let unreadable: Vec<String> = unreadable.iter().map(|it| it.to_string()).collect();
    let mut turned = runs.to_vec();
    turned.reverse();
    let (one, other) = now.read(|today| {
        let of = |runs: &[Records]| today.standing(EVAL, runs, &unreadable);
        (of(runs), of(&turned))
    });
    assert_eq!(json!(one).to_string(), json!(other).to_string());
    let all = one.run.iter().chain(&one.others);
    let remarks = all.flat_map(|it| &it.remarks).chain(&one.remarks);
    remarks.for_each(|it| assert_sentence(it));
    one
}

fn standing(runs: &[Records]) -> Standing {
    standing_in(&now(), runs, &[])
}

fn own(standing: &Standing) -> Option<&str> {
    standing.run.as_ref().map(|it| it.run.as_str())
}

fn others(standing: &Standing) -> Vec<&str> {
    standing.others.iter().map(|it| it.run.as_str()).collect()
}

#[test]
fn an_eval_with_no_live_run_is_not_run_yet() {
    let script = |run: &mut Run| run.models = Models::Script("comply".into());
    let elsewhere = |run: &mut Run| run.eval = "the-chat/another".into();
    let runs = [
        at(sound(), "dry-1", "10:00", script),
        at(sound(), "dry-2", "11:00", script),
        at(sound(), "elsewhere", "12:00", elsewhere),
    ];
    for runs in [&runs[..], &[]] {
        let it = standing(runs);
        assert_eq!((it.status, own(&it)), (NotRunYet, None));
        assert!(it.others.is_empty() && it.remarks.is_empty());
    }
}

#[test]
fn the_newest_run_with_the_definitions_own_models_gives_the_status() {
    let missed = changed(sound(), |it| {
        it.trials[0].looked_for[0].reached = Recorded(false);
    });
    let runs = [
        at(sound(), "older", "10:00", same),
        at(of_cases(6, 0).done(), "own", "11:00", same),
        at(
            missed.clone(),
            "another",
            "12:00",
            with_model("for-nothing"),
        ),
        at(sound(), "another-older", "09:00", with_model("for-nothing")),
        at(sound(), "third", "13:00", with_model("a-judge")),
    ];
    let it = standing(&runs);
    assert_eq!((it.status, own(&it)), (ReadWithCare, Some("own")));
    assert_eq!(others(&it), ["third", "another"]);
    let status: Vec<Status> = it.others.iter().map(|it| it.status).collect();
    assert_eq!(status, [LeanOnIt, CantConclude]);
    let models = it.others.iter().flat_map(|it| it.roles.values());
    let models: Vec<&str> = models.map(|it| it.model.as_str()).collect();
    assert_eq!(models, ["a-judge", "for-nothing"]);
    assert_eq!(it.remarks, Vec::<String>::new());

    let without = standing(&runs[2..]);
    assert_eq!((without.status, own(&without)), (NotRunYet, None));
    assert_eq!(others(&without), ["third", "another"]);
}

#[test]
fn a_run_in_short_has_what_its_report_says_of_the_status() {
    let mut now = now();
    now.cases[0]["asks"] = json!("Is it high tide?");
    let it = standing_in(&now, &[sound()], &[]);
    let said = "These parts of the definition have changed since the run: cases.";
    assert_eq!(it.run.map(|it| it.remarks), Some(vec![said.to_string()]));
}

#[test]
fn of_two_runs_that_started_together_the_later_id_is_the_newest() {
    let runs = [
        at(sound(), "b", "10:00", same),
        at(of_cases(6, 0).done(), "a", "10:00", same),
    ];
    assert_eq!(own(&standing(&runs)), Some("b"));
}

#[test]
fn another_provider_or_parameter_is_not_the_definitions_own() {
    let provider = |run: &mut Run| {
        let roles = run.configuration.roles.values_mut();
        roles.for_each(|it| it.provider = "another".into());
    };
    let no_target = |run: &mut Run| run.configuration.roles.clear();
    for change in [provider, no_target] {
        let it = standing(&[at(sound(), "one", "10:00", change)]);
        assert_eq!((it.status, others(&it)), (NotRunYet, vec!["one"]));
        assert_eq!(it.others[0].parameters_that_differ, Some(vec![]));
    }

    // One value differs, one is only in the run, and one only in the definition.
    let parameters = json!({ "tone": "kind", "place": "quay", "same": "yes" });
    let now = eval_now(&[("parameters", parameters)]);
    let with = |of: &[(&str, &str)]| {
        let of = of
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()));
        let of = of.collect();
        at(sound(), "one", "10:00", |run| {
            run.configuration.parameters = of
        })
    };
    let it = standing_in(
        &now,
        &[with(&[("tone", "rude"), ("same", "yes"), ("age", "9")])],
        &[],
    );
    assert_eq!((it.status, others(&it)), (NotRunYet, vec!["one"]));
    let differ = ["age", "place", "tone"].map(String::from).to_vec();
    assert_eq!(it.others[0].parameters_that_differ, Some(differ));
    let own_ones = [("tone", "kind"), ("same", "yes"), ("place", "quay")];
    let it = standing_in(&now, &[with(&own_ones)], &[]);
    assert_eq!(own(&it), Some("one"));

    let now = eval_now(&[("roles.target.provider", json!("another"))]);
    let it = standing_in(&now, &[at(sound(), "one", "10:00", provider)], &[]);
    assert_eq!(own(&it), Some("one"));
}

#[test]
fn runs_that_differ_only_in_a_parameter_are_listed_apart() {
    let tone = |tone: &str| {
        let tone = tone.to_string();
        move |run: &mut Run| {
            run.configuration.parameters.insert("tone".into(), tone);
        }
    };
    let it = standing(&[
        at(sound(), "kind", "10:00", tone("kind")),
        at(sound(), "rude", "11:00", tone("rude")),
        at(sound(), "kind-again", "12:00", tone("kind")),
    ]);
    assert_eq!(others(&it), ["kind-again", "rude"]);
}

#[test]
fn a_run_with_too_many_trials_counts_as_one_that_cannot_be_read() {
    let mut large = at(sound(), "large", "12:00", same);
    // Every trial has the number of the first, so that one score is enough.
    large.trials = vec![large.trials[0].clone(); 1_000_001];
    let unreadable: Vec<String> = vec![];
    let runs = [at(sound(), "small", "10:00", same), large];
    let it = now().read(|today| today.standing(EVAL, &runs, &unreadable));
    assert_eq!((it.status, own(&it)), (ReadWithCare, Some("small")));
    assert_eq!(it.unreadable, ["large"]);
}

#[test]
fn a_run_with_another_judge_is_not_the_definitions_own() {
    let judge = json!({
        "provider": "example", "model": "a-judge", "input_tokens": 5, "output_tokens": 5,
    });
    let now = eval_now(&[("roles.judge", judge)]);
    // The target is the definition's own both times.
    let judged_by = |model: &str| {
        let judge = Model {
            provider: "example".into(),
            model: model.into(),
        };
        at(sound(), "one", "10:00", |run| {
            run.configuration.roles.insert(Role::Judge, judge);
        })
    };
    let it = standing_in(&now, &[judged_by("another-judge")], &[]);
    assert_eq!((it.status, own(&it)), (NotRunYet, None));
    assert_eq!(others(&it), ["one"]);
    let it = standing_in(&now, &[judged_by("a-judge")], &[]);
    assert_eq!((own(&it), others(&it)), (Some("one"), vec![]));
}

#[test]
fn a_role_that_only_the_definition_names_does_not_matter() {
    let attacker = json!({
        "provider": "example", "model": "an-attacker", "input_tokens": 5, "output_tokens": 5,
    });
    let now = eval_now(&[("roles.attacker", attacker)]);
    let it = standing_in(&now, &[sound()], &[]);
    assert!(it.run.is_some());
}

#[test]
fn no_run_is_the_definitions_own_when_its_models_cannot_be_told() {
    for changes in [
        ("roles.target.model", json!(7)),
        ("roles.target.model", json!(null)),
        ("roles", json!(null)),
        ("parameters", json!("kind")),
        ("parameters", json!({ "tone": 7 })),
    ] {
        let now = eval_now(&[changes]);
        let it = standing_in(&now, &[sound()], &[]);
        assert_eq!((it.status, it.run.is_none()), (NotRunYet, true));
        assert_eq!(it.others[0].parameters_that_differ, None);
        assert_eq!(it.remarks.len(), 1);
        assert!(it.remarks[0].contains("which models and parameters are its own"));
        assert_eq!(standing_in(&now, &[], &[]).remarks, Vec::<String>::new());
    }
}

#[test]
fn a_run_that_cannot_be_read_is_named_and_allows_read_with_care() {
    let missed = changed(sound(), |it| {
        it.trials[0].looked_for[0].reached = Recorded(false);
    });
    let other = at(sound(), "other", "09:00", with_model("for-nothing"));
    let it = standing_in(&now(), &[sound(), other], &["torn"]);
    assert_eq!(
        (it.status, it.others[0].status),
        (ReadWithCare, ReadWithCare)
    );
    assert_eq!(it.unreadable, ["torn"]);
    assert_eq!(it.remarks.len(), 1);
    assert!(it.remarks[0].contains("may be the newest: `torn`."));
    // It makes nothing better.
    assert_eq!(
        standing_in(&now(), &[missed], &["torn"]).status,
        CantConclude
    );

    let it = standing_in(&now(), &[], &["torn", "also-torn"]);
    assert_eq!((it.status, own(&it)), (NotRunYet, None));
    assert!(it.remarks[0].contains("may have the models of the definition: `torn`, `also-torn`."));
}
