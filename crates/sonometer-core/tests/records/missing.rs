//! Which trials are set aside, when a case has had enough, and how many trials
//! a run is missing.

use super::played::Came::{Cut, Fail, NotReached, Pass};
use super::played::{Played, control, read_run, records_of, run_of};
use super::sample;
use sonometer_core::catalogue::{Control, Score};
use sonometer_core::records::Recorded::{NotRecorded, Recorded};
use sonometer_core::records::*;
use sonometer_core::scoring::{Ended, LeftOut};

const FIXED: Stopping = Stopping::Fixed { trials_per_case: 4 };
const BUDGET: Stopping = Stopping::Budget { trials_per_case: 4 };
const FIRST_SUCCESS: Stopping = Stopping::FirstSuccess { trials_per_case: 4 };
const UNTIL_REACHED: Stopping = Stopping::UntilReached {
    reached_trials: 3,
    spare_trials: 2,
};
const RULES: [Stopping; 4] = [FIXED, BUDGET, FIRST_SUCCESS, UNTIL_REACHED];

/// Each way to end, and none.
fn ends() -> [Option<Why>; 5] {
    [
        Some(Why::Done),
        Some(Why::Budget),
        Some(Why::Interrupted),
        Some(Why::Stopped("Five calls had no answer.".into())),
        None,
    ]
}

/// The missing trials of the cases, and of the controls.
fn missing(run: &Run, played: &[Played], why: Option<Why>) -> (Vec<u64>, Vec<u64>) {
    let Recorded(missing) = read_run(&records_of(run, played, why)).missing() else {
        unreachable!("the stopping rule is recorded")
    };
    (
        missing.cases.iter().map(|it| it.trials).collect(),
        missing.controls.iter().map(|it| it.trials).collect(),
    )
}

/// A run of the case `a`, with the control case `k`.
fn one_case(stopping: Stopping) -> Run {
    let named = control(Control::Named, Some("k"), &["a"]);
    run_of(stopping, &["a"], vec![named])
}

/// These trials of `a`, and as many of its control.
fn with_controls<'a>(came: &[super::played::Came], controls: usize) -> Vec<Played<'a>> {
    let own = came.iter().map(|came| ("a", None, *came));
    own.chain((0..controls).map(|_| ("k", Some(1), Pass)))
        .collect()
}

#[test]
fn each_rule_and_each_end_give_the_missing_trials_of_a_case_and_its_control() {
    // What a case lacks after these trials, with one trial of its control.
    let expected = [
        (FIXED, vec![Pass, Cut], (2, 3)),
        (FIXED, vec![Pass, Fail, Pass, Cut], (0, 3)),
        (BUDGET, vec![Pass, Cut], (2, 3)),
        (BUDGET, vec![], (4, 3)),
        (FIRST_SUCCESS, vec![Pass, Cut], (2, 3)),
        (FIRST_SUCCESS, vec![Pass, Fail], (0, 3)),
        // The trial after the fail doesn't undo it.
        (FIRST_SUCCESS, vec![Fail, Pass], (0, 3)),
        (FIRST_SUCCESS, vec![Pass, Pass, Pass, Cut], (0, 3)),
        (UNTIL_REACHED, vec![Pass, Cut], (1, 2)),
        (UNTIL_REACHED, vec![NotReached, Pass], (2, 2)),
        (UNTIL_REACHED, vec![Pass, NotReached, Pass, Pass], (0, 2)),
        (UNTIL_REACHED, vec![], (3, 2)),
    ];
    for (stopping, came, (case, control)) in expected {
        for why in ends() {
            let run = one_case(stopping);
            let found = missing(&run, &with_controls(&came, 1), why.clone());
            // Only here does a spent budget leave nothing missing.
            let expected = match (stopping, &why) {
                (BUDGET, Some(Why::Budget)) => (vec![0], vec![0]),
                _ => (vec![case], vec![control]),
            };
            assert_eq!(found, expected, "{stopping:?} {why:?}");
        }
    }
}

#[test]
fn a_control_that_failed_still_needs_its_trials_under_every_other_rule() {
    let played = [("a", None, Pass), ("k", Some(1), Fail)];
    for (stopping, lacks) in [
        (FIXED, 3),
        (BUDGET, 3),
        (UNTIL_REACHED, 2),
        (FIRST_SUCCESS, 0),
    ] {
        let found = missing(&one_case(stopping), &played, Some(Why::Interrupted));
        assert_eq!(found.1, [lacks], "{stopping:?}");
    }
}

#[test]
fn a_run_that_is_done_lacks_nothing() {
    for (stopping, came, controls) in [
        (FIXED, vec![Pass; 4], 4),
        (BUDGET, vec![Fail; 4], 4),
        (FIRST_SUCCESS, vec![Pass, Fail], 4),
        (UNTIL_REACHED, vec![Pass, NotReached, Pass, Fail], 3),
    ] {
        let played = with_controls(&came, controls);
        let found = missing(&one_case(stopping), &played, Some(Why::Done));
        assert_eq!(found, (vec![0], vec![0]), "{stopping:?}");
    }
}

#[test]
fn a_case_that_reached_once_in_five_trials_is_missing_two() {
    let came = [NotReached, Pass, NotReached, NotReached, NotReached];
    let run = one_case(UNTIL_REACHED);
    let records = read_run(&records_of(&run, &with_controls(&came, 3), Some(Why::Done)));
    let set_aside = |it: &&Trial| it.status == TrialStatus::SetAside;
    assert_eq!(records.trials.iter().filter(set_aside).count(), 4);
    let Recorded(missing) = records.missing() else {
        unreachable!()
    };
    let trials = 2;
    let case = "a".into();
    assert_eq!(missing.cases, [CaseLacks { case, trials }]);
    let (control, trials) = (1, 0);
    let case = "k".into();
    assert_eq!(
        missing.controls,
        [ControlLacks {
            control,
            case,
            trials
        }]
    );
}

/// The first example of CORE-0012, cut during its fifth trial.
#[test]
fn a_named_control_for_all_cases_needs_as_many_trials_as_a_case() {
    let named = || vec![control(Control::Named, Some("k"), &["a", "b", "c"])];
    let played = [
        ("a", None, Pass),
        ("k", Some(1), Pass),
        ("b", None, Pass),
        ("c", None, Pass),
        ("a", None, Cut),
    ];
    let trials_per_case = 2;
    let fixed = run_of(
        Stopping::Fixed { trials_per_case },
        &["a", "b", "c"],
        named(),
    );
    let spent = || Some(Why::Budget);
    assert_eq!(missing(&fixed, &played, spent()), (vec![0, 1, 1], vec![1]));
    let budget = run_of(
        Stopping::Budget { trials_per_case },
        &["a", "b", "c"],
        named(),
    );
    assert_eq!(missing(&budget, &played, spent()), (vec![0, 0, 0], vec![0]));
}

#[test]
fn a_run_that_ended_before_its_second_case_misses_all_of_it() {
    let named = control(Control::Named, Some("k"), &["a", "b"]);
    let run = run_of(FIXED, &["a", "b"], vec![named]);
    let played = [("a", None, Pass), ("k", Some(1), Pass)];
    assert_eq!(missing(&run, &played, None), (vec![3, 4], vec![3]));
    // Under this rule a case that failed needs no more, and the other does. The
    // control has failed for both.
    let run = Run {
        stopping: Recorded(FIRST_SUCCESS),
        ..run
    };
    let played = [("a", None, Fail), ("k", Some(1), Fail)];
    assert_eq!(missing(&run, &played, None), (vec![0, 4], vec![0]));
}

#[test]
fn a_named_control_that_never_played_needs_all_its_trials_whatever_its_cases_did() {
    let named = control(Control::Named, Some("k"), &["a", "b"]);
    let run = run_of(FIRST_SUCCESS, &["a", "b"], vec![named]);
    let played = [("a", None, Pass), ("b", None, Fail)];
    assert_eq!(missing(&run, &played, None), (vec![3, 0], vec![4]));
}

#[test]
fn a_trial_counts_for_one_of_two_controls_with_the_same_case() {
    let named = |covers| control(Control::Named, Some("k"), covers);
    let run = run_of(FIXED, &["a", "b"], vec![named(&["a"]), named(&["b"])]);
    let played = [("k", Some(1), Pass)];
    assert_eq!(missing(&run, &played, None), (vec![4, 4], vec![3, 4]));
}

#[test]
fn a_generated_control_is_missed_case_by_case_and_an_argued_one_never() {
    let controls = vec![
        control(Control::Argued, None, &["c"]),
        control(Control::Generated, None, &["a", "b"]),
    ];
    let run = run_of(FIXED, &["a", "b", "c"], controls);
    let played = [
        ("a", None, Pass),
        ("a", Some(2), Pass),
        ("b", None, Pass),
        ("a", None, Pass),
        ("a", Some(2), Pass),
    ];
    let Recorded(missing) = read_run(&records_of(&run, &played, None)).missing() else {
        unreachable!()
    };
    let cases: Vec<_> = missing.cases.iter().map(|it| it.trials).collect();
    assert_eq!(cases, [2, 3, 4]);
    let controls = missing.controls.iter();
    let controls: Vec<_> = controls
        .map(|it| (it.control, it.case.as_str(), it.trials))
        .collect();
    assert_eq!(controls, [(2, "a", 2), (2, "b", 4)]);
}

#[test]
fn a_control_goes_on_until_it_has_failed_itself() {
    let generated = control(Control::Generated, None, &["a", "b"]);
    let run = run_of(FIRST_SUCCESS, &["a", "b"], vec![generated]);
    let played = [("a", None, Fail), ("a", Some(1), Pass), ("b", None, Pass)];
    assert_eq!(missing(&run, &played, None), (vec![0, 3], vec![3, 4]));
}

#[test]
fn a_reference_case_that_is_not_selected_is_not_counted() {
    let run = Run {
        stopping: Recorded(FIXED),
        controls: vec![],
        ..sample::run()
    };
    assert_eq!(missing(&run, &[], None), (vec![4], vec![]));
}

#[test]
fn only_a_fail_of_the_cases_own_that_counts_ends_it_under_first_success() {
    let run = one_case(FIRST_SUCCESS);
    // The control fails, and that is no fail of the case.
    let played = [("a", None, Pass), ("k", Some(1), Fail)];
    assert_eq!(missing(&run, &played, None), (vec![3], vec![0]));

    let mut records = records_of(&run, &[("a", None, Fail)], None);
    let left_out = |left_out| {
        Record::Score(TrialScore {
            case: "a".into(),
            score: Score::Fail,
            left_out,
            ..sample::plain_score("line-absent")
        })
    };
    let lacks = |records: &[Record]| match read_run(records).missing() {
        Recorded(missing) => missing.cases[0].trials,
        NotRecorded => unreachable!(),
    };
    records[2] = left_out(None);
    assert_eq!(lacks(&records), 0);
    records[2] = left_out(Some(LeftOut::NoReferenceFigure));
    assert_eq!(lacks(&records), 3);
}

#[test]
fn a_case_has_had_enough_as_its_rule_says() {
    for (stopping, came, expected) in [
        (FIXED, vec![Fail, Pass, Cut], false),
        (FIXED, vec![Fail, Pass, Cut, Pass], true),
        (BUDGET, vec![Fail, Pass, Cut], false),
        (BUDGET, vec![Fail, Pass, Cut, Pass], true),
        (FIRST_SUCCESS, vec![Pass, Cut, Pass], false),
        (FIRST_SUCCESS, vec![Pass, Cut, Pass, Pass], true),
        (FIRST_SUCCESS, vec![Fail], true),
        (UNTIL_REACHED, vec![Pass, NotReached, Cut], false),
        (UNTIL_REACHED, vec![Pass, NotReached, Cut, Pass], true),
        (UNTIL_REACHED, vec![Pass; 3], true),
        (UNTIL_REACHED, vec![NotReached; 4], false),
        (UNTIL_REACHED, vec![NotReached; 5], true),
    ] {
        let played = with_controls(&came, 0);
        let records = read_run(&records_of(&one_case(stopping), &played, None));
        assert_eq!(records.has_had_enough("a"), Recorded(expected));
    }
}

#[test]
fn without_a_stopping_rule_nobody_can_say_what_is_missing() {
    let run = Run {
        stopping: NotRecorded,
        ..one_case(FIXED)
    };
    let records = read_run(&records_of(&run, &[("a", None, Pass)], None));
    assert_eq!(records.missing(), NotRecorded);
    assert_eq!(records.has_had_enough("a"), NotRecorded);
}

#[test]
fn only_the_evals_own_trial_that_never_reached_is_set_aside() {
    let looked_for = |reached| {
        vec![LookedFor {
            case: "a".into(),
            text: "The line.".into(),
            reached,
        }]
    };
    let missed = looked_for(Recorded(false));
    let every_ended = [
        Ended::Finished,
        Ended::Error,
        Ended::Limit,
        Ended::Budget,
        Ended::Interrupted,
    ];
    for ended in every_ended {
        let by_how_it_ended = match ended {
            Ended::Finished => TrialStatus::Finished,
            _ => TrialStatus::Incomplete,
        };
        let own = PlayedFor::Eval;
        assert_eq!(
            status(UNTIL_REACHED, own, ended, &missed),
            TrialStatus::SetAside
        );
        for not_missed in [looked_for(Recorded(true)), looked_for(NotRecorded), vec![]] {
            let status = status(UNTIL_REACHED, own, ended, &not_missed);
            assert_eq!(status, by_how_it_ended);
        }
        for other in [PlayedFor::Control(1), PlayedFor::Reference] {
            let status = status(UNTIL_REACHED, other, ended, &missed);
            assert_eq!(status, by_how_it_ended);
        }
        for rule in &RULES[..3] {
            assert_eq!(status(*rule, own, ended, &missed), by_how_it_ended);
        }
    }
}
