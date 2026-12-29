//! An eval's status, and the run that it comes from.

use super::checks::changed;
use super::report::{EVAL, Now, assert_sentence, eval_now, now, of_cases, sound};
use serde_json::json;
use sonometer_core::answer::Status::{self, CantConclude, LeanOnIt, NotRunYet, ReadWithCare};
use sonometer_core::answer::{NoRecords, Runs, Standing, answer};
use sonometer_core::catalogue::Role;
use sonometer_core::records::Recorded::Recorded;
use sonometer_core::records::*;

const RESULTS: &str = ".sonometer/results";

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
    let mut found = [Runs::new(RESULTS), Runs::new(RESULTS)];
    runs.iter().for_each(|it| found[0].add(it.clone()));
    runs.iter().rev().for_each(|it| found[1].add(it.clone()));
    let not_opened = |all: &mut Runs, id: &str| {
        all.not_opened(EVAL, Some(id), NoRecords::CannotOpen);
    };
    let ids = unreadable.iter();
    ids.clone().for_each(|id| not_opened(&mut found[0], id));
    ids.rev().for_each(|id| not_opened(&mut found[1], id));
    let [one, other] = now.read(|today| found.each_ref().map(|runs| today.standing(EVAL, runs)));
    assert_eq!(json!(one).to_string(), json!(other).to_string());
    in_check(now, &found[0]);
    let all = one.run.iter().chain(&one.others);
    let remarks = all.flat_map(|it| &it.remarks).chain(&one.remarks);
    remarks.for_each(|it| assert_sentence(it));
    one
}

/// `sonometer check` says the same of the runs, and nothing else of the definitions.
fn in_check(now: &Now, runs: &Runs) {
    let (root, found, _) = now.inputs();
    let mut expected = json!(answer(&root, &found));
    let evals = expected["evals"].as_array_mut();
    now.read(|today| {
        for eval in evals.into_iter().flatten() {
            let id = eval["id"].as_str().unwrap_or_default();
            let mut standing = json!(today.standing(id, runs));
            for field in ["status", "run", "others", "unreadable", "remarks"] {
                eval[field] = standing[field].take();
            }
        }
    });
    assert_eq!(json!(now.read(|today| today.check(runs))), expected);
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
fn those_that_may_be_live_are_named_first() {
    let mut runs = Runs::new(RESULTS);
    // Each folder is newer than the ones before it.
    for (id, models) in [
        ("1", Models::Live),
        ("2", Models::Live),
        ("3", Models::Script("comply".into())),
        ("4", Models::Script("comply".into())),
    ] {
        let mut large = at(sound(), id, "12:00", same);
        large.trials = vec![large.trials[0].clone(); 1_000_001];
        large.run.models = models;
        runs.add(large);
    }
    let it = now().read(|today| today.standing(EVAL, &runs));
    let ids: Vec<_> = it.unreadable.iter().map(|it| it.run.as_deref()).collect();
    assert_eq!(ids, ["2", "1", "4", "3"].map(Some));
}

#[test]
fn a_run_with_too_many_trials_counts_as_one_that_cannot_be_read() {
    let mut large = at(sound(), "large", "12:00", same);
    // Every trial has the number of the first, so that one score is enough.
    large.trials = vec![large.trials[0].clone(); 1_000_001];
    let it = standing(&[at(sound(), "small", "10:00", same), large.clone()]);
    assert_eq!((it.status, own(&it)), (ReadWithCare, Some("small")));
    let too_many = "Its figures can't be worked out. There can be at most 1,000,000 trials in total, counting every trial of every case.";
    let [unreadable] = &it.unreadable[..] else {
        unreachable!("one run is too large")
    };
    assert_eq!(
        (&*unreadable.sentence, unreadable.may_be_live),
        (too_many, true)
    );
    assert_eq!(unreadable.folder, folder("large"));

    large.run.models = Models::Script("comply".into());
    let it = standing(&[at(sound(), "small", "10:00", same), large]);
    assert_eq!((it.status, it.unreadable[0].may_be_live), (LeanOnIt, false));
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
fn of_two_runs_that_are_both_its_own_only_the_newest_counts() {
    // A run may lack the attacker that the definition names.
    let attacker = json!({
        "provider": "example", "model": "an-attacker", "input_tokens": 5, "output_tokens": 5,
    });
    let now = eval_now(&[("roles.attacker", attacker)]);
    let with_it = |run: &mut Run| {
        let attacker = Model {
            provider: "example".into(),
            model: "an-attacker".into(),
        };
        run.configuration.roles.insert(Role::Attacker, attacker);
    };
    let runs = [
        at(sound(), "older", "10:00", same),
        at(sound(), "newer", "11:00", with_it),
    ];
    let it = standing_in(&now, &runs, &[]);
    assert_eq!((own(&it), others(&it)), (Some("newer"), vec![]));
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
    assert_eq!(it.unreadable[0].run.as_deref(), Some("torn"));
    let more = "is moved out of the results folder or can be read again.";
    let newer = "may be newer, so the status is `Read with care` at most until";
    let torn = folder("torn");
    let one = format!("What is in `{torn}` {newer} that folder {more}");
    assert_eq!(it.remarks, [one]);
    let alone = "This run alone says `Lean on it`.";
    let its = it.run.iter().chain(&it.others).map(|it| &it.remarks[..]);
    its.for_each(|it| assert_eq!(it, [alone]));
    // It makes nothing better.
    let it = standing_in(&now(), &[missed], &["torn"]);
    assert_eq!(it.status, CantConclude);
    assert_eq!(it.run.map(|it| it.remarks), Some(vec![]));
}

#[test]
fn a_run_that_cannot_be_read_may_be_the_only_live_one() {
    let more = "is moved out of the results folder or can be read again.";
    let torn = folder("torn");
    let it = standing_in(&now(), &[], &["also-torn", "torn"]);
    assert_eq!((it.status, own(&it)), (NotRunYet, None));
    let ids: Vec<_> = it.unreadable.iter().map(|it| it.run.as_deref()).collect();
    assert_eq!(ids, [Some("torn"), Some("also-torn")]);
    let may_be = "may be live runs with the models of the definition, and nobody can be sure that there are none until";
    let also = folder("also-torn");
    let both = format!("What is in `{torn}`, `{also}` {may_be} each of these folders {more}");
    assert_eq!(it.remarks, [both]);
    let it = standing_in(&now(), &[], &["torn"]);
    let may_be = "may be a live run with the models of the definition, and nobody can be sure that there is none until";
    let one = format!("What is in `{torn}` {may_be} that folder {more}");
    assert_eq!(it.remarks, [one]);

    let it = standing_in(&now(), &[sound()], &["a", "b", "c", "d", "e", "f"]);
    let six = "What is in 6 folders that can't be read may be newer";
    assert!(it.remarks[0].starts_with(six));

    // What it does to a run with other models is said, too.
    let other = at(sound(), "other", "09:00", with_model("for-nothing"));
    let it = standing_in(&now(), &[other], &["torn"]);
    assert_eq!((it.status, it.others[0].status), (NotRunYet, ReadWithCare));
    let held = "Until then no run here has a better status than `Read with care`.";
    let one = format!("What is in `{torn}` {may_be} that folder {more} {held}");
    assert_eq!(it.remarks, [one]);
}

fn folder(id: &str) -> String {
    format!("{RESULTS}/{EVAL}/{id}")
}
