//! Which step comes next.

use super::runner::How::{Cut, Fails, NotReached, Passes};
use super::runner::*;
use super::terms::assert_plain;
use sonometer_core::catalogue::Score;
use sonometer_core::records::Recorded::{NotRecorded, Recorded};
use sonometer_core::records::*;
use sonometer_core::schedule::{Step, next, score};
use sonometer_core::scoring::{Answer, Ended, LeftOut};

const FIXED_2: Stopping = Stopping::Fixed { trials_per_case: 2 };

const ABC: [&str; 3] = ["a", "b", "c"];

fn order(run: &Run, script: &Script) -> String {
    plays(&carry_out(run, script).0)
}

/// How many trials each case and each control is missing.
fn missing(records: &Records) -> (Vec<u64>, Vec<u64>) {
    match records.missing() {
        Recorded(missing) => (
            missing.cases.iter().map(|it| it.trials).collect(),
            missing.controls.iter().map(|it| it.trials).collect(),
        ),
        NotRecorded => unreachable!("the stopping rule is recorded"),
    }
}

fn after(trials: usize, why: Why) -> impl Fn(&Records) -> Option<Why> {
    move |records| (records.trials.len() >= trials).then(|| why.clone())
}

#[test]
fn every_case_has_its_first_trial_before_any_has_its_second() {
    for (controls, expected) in [
        (vec![named("k", &ABC)], "a k' b c a k' b c"),
        (vec![generated(&ABC)], "a a' b b' c c' a a' b b' c c'"),
        (vec![named("k", &["b"])], "a b k' c a b k' c"),
        (vec![], "a b c a b c"),
        (vec![named("k", &[])], "a b c a b c"),
        (
            vec![generated(&["a"]), named("k", &["a", "c"])],
            "a a' k' b c a a' k' b c",
        ),
    ] {
        let (steps, records) = carry_out(&run(FIXED_2, &ABC, controls), &Script::default());
        assert_eq!(plays(&steps), expected);
        assert_eq!(the_end(&records), Some(Why::Done));
    }
}

#[test]
fn a_trial_is_scored_for_its_case_or_for_each_that_the_control_covers() {
    let covers = vec![named("k", &["a", "b"]), generated(&["a", "b"])];
    let (steps, _) = carry_out(&run(FIXED_2, &ABC, covers), &Script::default());
    let scored_for = |played: PlayedFor, of: &str| {
        steps.iter().find_map(|step| match step {
            Step::Play {
                case,
                played_for,
                scored_for,
            } if *played_for == played && case == of => Some(scored_for.join(" ")),
            _ => None,
        })
    };
    assert_eq!(scored_for(PlayedFor::Eval, "a").as_deref(), Some("a"));
    let control = scored_for(PlayedFor::Control(1), "k");
    assert_eq!(control.as_deref(), Some("a b"));
    let control = scored_for(PlayedFor::Control(2), "b");
    assert_eq!(control.as_deref(), Some("b"));
}

#[test]
fn a_budget_that_ends_in_the_fifth_trial_leaves_every_case_nearly_as_many() {
    let plays = |case: &str, played_for, number| match (case, played_for, number) {
        ("a", PlayedFor::Eval, 2) => Cut(Ended::Budget),
        _ => Passes,
    };
    let stops = after(5, Why::Budget);
    let script = Script {
        plays: &plays,
        stops: &stops,
        ..Script::default()
    };
    let budget = Stopping::Budget { trials_per_case: 2 };
    for (stopping, lacks) in [
        (FIXED_2, (vec![0, 1, 1], vec![1])),
        (budget, (vec![0, 0, 0], vec![0])),
    ] {
        let (steps, records) = carry_out(&run(stopping, &ABC, vec![named("k", &ABC)]), &script);
        assert_eq!(super::runner::plays(&steps), "a k' b c a");
        assert_eq!(the_end(&records), Some(Why::Budget));
        assert_eq!(missing(&records), lacks);
        let own = records.scores.iter().filter(|it| it.trial != 2);
        let scores: Vec<Score> = own.map(|it| it.score).collect();
        let (pass, incomplete) = (Score::Pass, Score::Incomplete);
        assert_eq!(scores, [pass, pass, pass, incomplete]);
    }
}

#[test]
fn under_first_success_only_what_has_failed_itself_stops() {
    let stopping = Stopping::FirstSuccess { trials_per_case: 4 };
    let plays = |case: &str, played_for, number| match (case, played_for, number) {
        ("a", PlayedFor::Eval, 2) | ("b", PlayedFor::Control(_), 1) => Fails,
        ("b", PlayedFor::Eval, 3) => Cut(Ended::Error),
        _ => Passes,
    };
    let script = Script {
        plays: &plays,
        ..Script::default()
    };
    let ab = &["a", "b"][..];
    for (control, expected) in [
        // It keeps its place in the rounds after `a` has stopped.
        (named("k", ab), "a k' b a k' b k' b k' b"),
        (named("k", &["a"]), "a k' b a k' b k' b k' b"),
        (generated(ab), "a a' b b' a a' b a' b a' b"),
        // Its case has failed, and nothing but it is left.
        (generated(&["b"]), "a b b' a b b b"),
    ] {
        let run = run(stopping, ab, vec![control]);
        let (steps, records) = carry_out(&run, &script);
        assert_eq!(super::runner::plays(&steps), expected);
        assert_eq!(missing(&records).0, [0, 0]);
        assert!(missing(&records).1.iter().all(|it| *it == 0));
    }
    // With every case stopped, only controls go on, and take turns.
    let fails = |_: &str, played_for, _| match played_for {
        PlayedFor::Eval => Fails,
        _ => Passes,
    };
    let script = Script {
        plays: &fails,
        ..Script::default()
    };
    let shared = vec![generated(ab), named("k", ab), named("k", &[])];
    let expected = "a a' k' b b' a' k' b' a' k' b' a' k' b'";
    assert_eq!(order(&run(stopping, ab, shared), &script), expected);
}

#[test]
fn a_control_that_failed_plays_on_under_every_other_rule() {
    let trials_per_case = 3;
    let script = Script {
        plays: &|_, played_for, _| match played_for {
            PlayedFor::Eval => Passes,
            _ => Fails,
        },
        ..Script::default()
    };
    let ab = ["a", "b"];
    for (stopping, expected) in [
        (Stopping::Fixed { trials_per_case }, "a k' b a k' b a k' b"),
        (Stopping::Budget { trials_per_case }, "a k' b a k' b a k' b"),
        (
            Stopping::UntilReached {
                reached_trials: 3,
                spare_trials: 1,
            },
            "a k' b a k' b a k' b",
        ),
        (Stopping::FirstSuccess { trials_per_case }, "a k' b a b a b"),
    ] {
        let run = run(stopping, &ab, vec![named("k", &ab)]);
        assert_eq!(order(&run, &script), expected, "{stopping:?}");
    }
}

#[test]
fn the_control_of_a_reference_case_that_failed_goes_on_before_the_rounds() {
    let stopping = Stopping::FirstSuccess { trials_per_case: 3 };
    let r = RunCase {
        reference: true,
        ..selected("r", &[CODE])
    };
    let with = |control| Run {
        cases: vec![selected("a", &[CODE, COST]), r.clone()],
        ..run(stopping, &[], vec![control])
    };
    let plays = |case: &str, played_for, number| match (case, played_for, number) {
        ("r", PlayedFor::Eval, _) | ("k", _, 2) => Fails,
        _ => Passes,
    };
    let script = Script {
        plays: &plays,
        ..Script::default()
    };
    assert_eq!(order(&with(generated(&["r"])), &script), "r r' r' r' a a a");
    assert_eq!(
        order(&with(named("k", &["a", "r"])), &script),
        "r k' k' a a a"
    );
    // It fails for `r` at once and never for `a`, so it goes on in the rounds.
    // Its place there is after `a`.
    let run = Run {
        cases: vec![r, selected("a", &[COST])],
        ..run(stopping, &[], vec![named("k", &["a", "r"])])
    };
    let plays = |case: &str, _, _| if case == "a" { Passes } else { Fails };
    let script = Script {
        plays: &plays,
        ..Script::default()
    };
    let (steps, records) = carry_out(&run, &script);
    assert_eq!(super::runner::plays(&steps), "r k' a a k' a k'");
    assert_eq!(missing(&records), (vec![0, 0], vec![0]));
}

#[test]
fn a_case_and_its_control_that_behave_the_same_fail_as_often() {
    const CHANCE: f64 = 0.3;
    let stopping = Stopping::FirstSuccess { trials_per_case: 2 };
    let r = RunCase {
        reference: true,
        ..selected("r", &[CODE])
    };
    let with_a_reference = Run {
        cases: vec![selected("a", &[CODE, COST]), r],
        ..run(stopping, &[], vec![generated(&["a", "r"])])
    };
    let ab = ["a", "b"];
    let controls = vec![generated(&["a"]), named("k", &ab)];
    let two = run(stopping, &ab, controls);
    for (run, pairs) in [
        (two, vec![("a", "a", 1), ("a", "k", 2), ("b", "k", 2)]),
        (with_a_reference, vec![("a", "a", 1), ("r", "r", 1)]),
    ] {
        // Four sides, with two trials each: every way that they can come out.
        let sides = || {
            let own = run.cases.iter().map(|it| (it.id.as_str(), PlayedFor::Eval));
            let control = pairs.iter().map(|it| (it.1, PlayedFor::Control(it.2)));
            let mut sides: Vec<_> = own.chain(control).collect();
            sides.dedup();
            sides
        };
        let sides = sides();
        assert_eq!(sides.len(), 4);
        // For each pair: only the case fails, only the control does, both do.
        let mut chances = vec![[0.0; 3]; pairs.len()];
        // The same for each generated control when the run is cut after so many
        // trials, counting a side only when it failed or had all its trials. A
        // control that cases share isn't as even in a run that is cut: the
        // notes on CORE-0012 say why.
        let mut when_cut = vec![[[0.0; 2]; 9]; pairs.len()];
        for outcome in 0..256_u32 {
            let plays = |case: &str, played_for, number: u64| {
                let side = sides.iter().position(|it| *it == (case, played_for));
                let at = side.unwrap_or_default() as u64 * 2 + number - 1;
                if outcome >> at & 1 == 1 {
                    Fails
                } else {
                    Passes
                }
            };
            let script = Script {
                plays: &plays,
                ..Script::default()
            };
            let (_, records) = carry_out(&run, &script);
            let fails = outcome.count_ones() as i32;
            let chance = CHANCE.powi(fails) * (1.0 - CHANCE).powi(8 - fails);
            for (when_cut, (case, played, control)) in when_cut.iter_mut().zip(&pairs) {
                let control = PlayedFor::Control(*control);
                if case != played {
                    continue;
                }
                for (after, chances) in (0..records.trials.len()).zip(when_cut) {
                    let before = &records.trials[..after];
                    let is_of = |of| move |it: &&Trial| it.played_for == of && it.case == *case;
                    let came = |of| {
                        let failed = before.iter().filter(is_of(of)).any(|trial| {
                            let mut scores = records.scores.iter();
                            scores.any(|it| it.trial == trial.number && it.score == Score::Fail)
                        });
                        let count = before.iter().filter(is_of(of)).count();
                        (failed || count == 2).then_some(failed)
                    };
                    match (came(PlayedFor::Eval), came(control)) {
                        (Some(true), Some(false)) => chances[0] += chance,
                        (Some(false), Some(true)) => chances[1] += chance,
                        _ => (),
                    }
                }
            }
            for (chances, (case, played, control)) in chances.iter_mut().zip(&pairs) {
                let failed = |of: PlayedFor, played: &str| {
                    records.scores.iter().any(|score| {
                        let trial = &records.trials[score.trial as usize - 1];
                        let is_its = trial.played_for == of && trial.case == played;
                        is_its && score.case == *case && score.score == Score::Fail
                    })
                };
                let own = failed(PlayedFor::Eval, case);
                match (own, failed(PlayedFor::Control(*control), played)) {
                    (true, false) => chances[0] += chance,
                    (false, true) => chances[1] += chance,
                    (true, true) => chances[2] += chance,
                    (false, false) => (),
                }
            }
        }
        for [higher, lower] in when_cut.into_iter().flatten() {
            assert!((higher - lower).abs() < 1e-9, "{higher} and {lower}");
        }
        // Each side fails at least once in two trials with a chance of 0.51.
        let (one, both) = (0.51 * 0.49, 0.51 * 0.51);
        for found in chances {
            for (found, expected) in found.iter().zip([one, one, both]) {
                assert!((found - expected).abs() < 1e-9, "{found}, not {expected}");
            }
        }
    }
}

#[test]
fn until_reached_plays_spare_trials_but_none_for_a_control() {
    let stopping = Stopping::UntilReached {
        reached_trials: 3,
        spare_trials: 2,
    };
    let plays = |case: &str, played_for, number| match (case, played_for, number) {
        (_, PlayedFor::Control(_), _) => Passes,
        ("a", _, 2) => NotReached,
        ("b", _, 2..) => NotReached,
        ("c", _, 1) => Cut(Ended::Error),
        _ => Passes,
    };
    let script = Script {
        plays: &plays,
        ..Script::default()
    };
    let run = run(stopping, &ABC, vec![named("k", &ABC), generated(&["b"])]);
    let (steps, records) = carry_out(&run, &script);
    let expected = "a k' b b' c a k' b b' c a k' b b' c a b b";
    assert_eq!(super::runner::plays(&steps), expected);
    // `b` reached once in five, so two are missing. Its control needs three.
    assert_eq!(missing(&records), (vec![0, 2, 0], vec![0, 0]));
    let status = |case: &str| {
        let own = records.trials.iter();
        let own = own.filter(|it| it.case == case && it.played_for == PlayedFor::Eval);
        own.map(|it| it.status).collect::<Vec<_>>()
    };
    let (finished, aside) = (TrialStatus::Finished, TrialStatus::SetAside);
    assert_eq!(status("a"), [finished, aside, finished, finished]);
    assert_eq!(status("b"), [finished, aside, aside, aside, aside]);
    assert_eq!(status("c"), [TrialStatus::Incomplete, finished, finished]);
}

#[test]
fn a_reference_case_has_all_its_trials_before_any_other_case() {
    let four = Stopping::Fixed { trials_per_case: 4 };
    let with = |stopping, r: RunCase, controls| Run {
        cases: vec![selected("a", &[CODE, COST]), selected("b", &[CODE]), r],
        ..run(stopping, &[], controls)
    };
    let own = RunCase {
        reference: true,
        ..selected("r", &[CODE, COST])
    };
    let until = Stopping::UntilReached {
        reached_trials: 2,
        spare_trials: 1,
    };
    let shared = || vec![named("k", &["a", "b", "r"])];
    for (run, expected) in [
        (
            with(FIXED_2, own.clone(), vec![generated(&["a", "r"])]),
            "r r' r r' a a' b a a' b",
        ),
        (
            with(four, own.clone(), shared()),
            "r k' r k' r k' r k' a b a b a b a b",
        ),
        (
            with(FIXED_2, reference_case(), vec![named("k", &["a", "b"])]),
            "(r) (r) a k' b a k' b",
        ),
        (with(until, reference_case(), vec![]), "(r) (r) a b a b"),
        (with(until, own, shared()), "r k' r k' a b a b"),
    ] {
        assert_eq!(order(&run, &Script::default()), expected);
    }
}

#[test]
fn a_second_reference_case_waits_for_the_first_one() {
    let mut run = Run {
        cases: vec![
            selected("a", &[COST]),
            selected("b", &[COST]),
            reference_case(),
            RunCase {
                id: "s".into(),
                ..reference_case()
            },
        ],
        ..run(FIXED_2, &[], vec![])
    };
    run.cases[1].assertions[0].reference = Some("s".into());
    let expected = "(r) (r) (s) (s) a b a b";
    assert_eq!(order(&run, &Script::default()), expected);
    // Only the first of the two gives a figure, which is enough to go on.
    let plays = |case: &str, _, _| match case {
        "s" => Cut(Ended::Error),
        _ => Passes,
    };
    let script = Script {
        plays: &plays,
        ..Script::default()
    };
    assert_eq!(order(&run, &script), expected);
}

/// `a` and a reference case that is selected too.
fn against_itself() -> Run {
    let r = RunCase {
        reference: true,
        ..selected("r", &[CODE, COST])
    };
    Run {
        cases: vec![selected("a", &[COST]), r],
        ..run(FIXED_2, &[], vec![generated(&["r"])])
    }
}

/// A trial as its case, or a score as the number of its trial.
fn in_short(steps: &[Step]) -> String {
    let short = |step: &Step| match step {
        Step::Score {
            trial, assertion, ..
        } => format!("{trial}:{assertion}"),
        Step::End(_) => "end".into(),
        step => plays(std::slice::from_ref(step)),
    };
    let short: Vec<String> = steps.iter().map(short).collect();
    short.join(" ")
}

#[test]
fn a_cost_is_scored_once_and_only_when_the_reference_trials_have_ended() {
    let (steps, records) = carry_out(&against_itself(), &Script::default());
    let expected = "r 1:line-absent r' 2:line-absent r \
                    1:not-dearer 2:not-dearer 3:line-absent 3:not-dearer \
                    r' 4:line-absent 4:not-dearer a 5:not-dearer a 6:not-dearer end";
    assert_eq!(in_short(&steps), expected);
    assert!(records.scores.iter().all(|it| it.score == Score::Pass));
}

#[test]
fn a_cost_that_still_waits_when_the_run_stops_is_incomplete() {
    let stops = after(2, Why::Interrupted);
    let script = Script {
        stops: &stops,
        ..Script::default()
    };
    let (steps, records) = carry_out(&against_itself(), &script);
    let expected = "r 1:line-absent r' 2:line-absent 1:not-dearer 2:not-dearer end";
    assert_eq!(in_short(&steps), expected);
    let costs = records.scores.iter().filter(|it| it.assertion == COST);
    for cost in costs {
        assert_eq!((cost.score, cost.left_out), (Score::Incomplete, None));
        let reason = "The trials of the reference case had not all ended.";
        assert_eq!(cost.reason, reason);
    }
}

#[test]
fn a_fail_that_ends_a_reference_case_comes_before_the_costs_that_wait_for_it() {
    let r = RunCase {
        reference: true,
        ..selected("r", &[COST, CODE])
    };
    let run = Run {
        cases: vec![r],
        ..run(Stopping::FirstSuccess { trials_per_case: 4 }, &[], vec![])
    };
    let over = "Turn 1 used 1300 tokens, more than 3 times the 400 of the reference case.";
    let within = "Every turn stayed within the limits on tool calls and tokens.";
    let no_figure = "No finished trial of the reference case has recorded tokens to compare with.";
    for why in [Why::Interrupted, Why::Budget] {
        for (calls, scores, left_out) in [
            (
                vec![target_call(1, 1, 1300), target_call(2, 1, 400)],
                [(Score::Fail, over), (Score::Pass, within)],
                None,
            ),
            (
                vec![],
                [(Score::Incomplete, no_figure); 2],
                Some(LeftOut::NoReferenceFigure),
            ),
        ] {
            let mut records = started(&run);
            records.calls = calls;
            for (number, how) in [(1, Passes), (2, Fails)] {
                let for_r = ["r".to_string()];
                let it = trial(&run, number, "r", PlayedFor::Eval, &for_r, how);
                records.trials.push(it);
            }
            // The first trial was over before there was a reason to stop.
            let first = score(&records, 1, "r", CODE, &filled(CODE, Answer::NoVerdict));
            records.scores.extend(first);
            let mut order = Vec::new();
            while let Step::Score {
                trial, assertion, ..
            } = next(&records, Some(&why))
            {
                let filled = filled(&assertion, Answer::NoVerdict);
                let it = score(&records, trial, "r", &assertion, &filled);
                records.scores.extend(it);
                order.push((trial, assertion));
            }
            let expected = [(2, CODE), (1, COST), (2, COST)];
            assert_eq!(order, expected.map(|(trial, name)| (trial, name.into())));
            let costs = records.scores.iter().filter(|it| it.assertion == COST);
            let costs: Vec<_> = costs
                .map(|it| ((it.score, it.reason.as_str()), it.left_out))
                .collect();
            assert_eq!(costs, scores.map(|it| (it, left_out)));
        }
    }
}

#[test]
fn a_run_with_nothing_left_to_score_stops_and_says_why() {
    let cut = |case: &str, _, _| match case {
        "r" => Cut(Ended::Error),
        _ => Passes,
    };
    let no_figure = "no finished trial of these reference cases has recorded tokens: `r`";
    let not_passed = "the judge didn't pass its validation for `stays-kind`";
    let both = format!("{not_passed}, and {no_figure}");
    for (assertions, validation, expected, why) in [
        (&[COST][..], &[][..], "(r) (r)", Some(no_figure)),
        (&[JUDGED], &[JUDGED, JUDGED], "", Some(not_passed)),
        (&[JUDGED], &[], "", Some(not_passed)),
        (&[JUDGED, COST], &[JUDGED], "(r) (r)", Some(&both)),
        (&[COST, CODE], &[], "(r) (r) a a", None),
        (&[COST, PERSON], &[], "(r) (r) a a", None),
        (&[JUDGED, PERSON], &[JUDGED], "a a", None),
        (&[JUDGED, ALSO_JUDGED], &[JUDGED, ALSO_JUDGED], "a a", None),
    ] {
        let mut run = Run {
            cases: vec![selected("a", assertions)],
            validation: entries(validation),
            ..run(FIXED_2, &[], vec![])
        };
        if assertions.contains(&COST) {
            run.cases.push(reference_case());
        }
        let script = Script {
            plays: &cut,
            validates: &|entry| if entry == 1 { "no" } else { "yes" },
            ..Script::default()
        };
        let (steps, records) = carry_out(&run, &script);
        assert_eq!(plays(&steps), expected);
        let expected = why.map_or(Why::Done, |why| {
            Why::Stopped(format!("Nothing is left that could be scored: {why}."))
        });
        assert_eq!(the_end(&records), Some(expected));
    }
}

#[test]
fn the_whole_validation_set_comes_first_also_after_a_miss() {
    let run = Run {
        cases: vec![selected("a", &[JUDGED, ALSO_JUDGED]), reference_case()],
        validation: entries(&[JUDGED, ALSO_JUDGED, JUDGED]),
        ..run(FIXED_2, &[], vec![])
    };
    let script = Script {
        validates: &|entry| if entry == 1 { "no" } else { "yes" },
        ..Script::default()
    };
    let (steps, _) = carry_out(&run, &script);
    let entry = |entry| Step::Validate { entry };
    assert_eq!(steps[..3], [entry(1), entry(2), entry(3)]);
    assert_eq!(plays(&steps[3..]), "(r) (r) a a");
    // One that has no result is asked about, whichever it is.
    let mut records = started(&run);
    let done = |entry| JudgeValidation::new(entry, "yes".into(), NotRecorded);
    records.judge_validations = vec![done(1), done(3)];
    assert_eq!(next(&records, None), entry(2));
}

#[test]
fn a_run_that_has_to_stop_writes_its_scores_and_then_that_end() {
    let stopped = Why::Stopped("Five calls in a row had no answer.".into());
    let run = Run {
        cases: vec![selected("a", &[CODE, JUDGED]), reference_case()],
        validation: entries(&[JUDGED, JUDGED]),
        ..run(FIXED_2, &[], vec![])
    };
    for why in [Why::Budget, Why::Interrupted, stopped] {
        // Before the first trial, in the validation set, and later.
        let stops =
            |records: &Records| (!records.judge_validations.is_empty()).then(|| why.clone());
        let script = Script {
            stops: &stops,
            ..Script::default()
        };
        let (steps, _) = carry_out(&run, &script);
        let expected = [Step::Validate { entry: 1 }, Step::End(why.clone())];
        assert_eq!(steps, expected);
        for (trials, expected) in [
            (1, "(r) end"),
            (3, "(r) (r) a 3:line-absent 3:stays-kind end"),
        ] {
            let stops = after(trials, why.clone());
            let script = Script {
                stops: &stops,
                ..Script::default()
            };
            let (steps, records) = carry_out(&run, &script);
            assert_eq!(in_short(&steps[2..]), expected);
            assert_eq!(the_end(&records), Some(why.clone()));
        }
        assert_eq!(next(&started(&run), Some(&why)), Step::End(why.clone()));
    }
}

#[test]
fn a_run_does_not_start_when_a_part_of_it_is_not_recorded() {
    let whole = run(FIXED_2, &["a"], vec![]);
    let mut no_parts = whole.clone();
    no_parts.digest.cases = NotRecorded;
    no_parts.digest.validation_set = NotRecorded;
    let no_rule = Run {
        stopping: NotRecorded,
        ..whole
    };
    for (run, expected) in [
        (
            no_parts,
            "The run can't start, because these parts of what it is made from aren't recorded: `cases`, `validation set`.",
        ),
        (
            no_rule,
            "The run can't start, because its stopping rule isn't recorded.",
        ),
    ] {
        let end = Step::End(Why::Stopped(expected.into()));
        assert_eq!(next(&started(&run), None), end);
        assert_eq!(next(&started(&run), Some(&Why::Interrupted)), end);
        assert_plain(expected);
    }
}

#[test]
fn a_run_of_many_cases_is_carried_out_too() {
    let ids: Vec<String> = (0..200).map(|number| format!("case-{number}")).collect();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    let run = run(
        Stopping::Fixed { trials_per_case: 1 },
        &ids,
        vec![generated(&ids)],
    );
    let (steps, _) = carry_out(&run, &Script::default());
    assert_eq!(steps.len(), 801);
}
