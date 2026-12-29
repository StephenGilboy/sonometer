//! The eval beside its named and generated controls.

use super::invented::Came::{F, I, Out, P};
use super::invented::*;
use sonometer_core::catalogue::{Control, Metric};
use sonometer_core::records::Recorded::NotRecorded;
use sonometer_core::records::{PlayedFor, Run, RunControl, Stopping, Why};
use sonometer_core::results::{Comparison, Counted, Figures, Found, SignTest};
use std::collections::BTreeMap;

const TEN: [&str; 10] = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"];

fn compared(figures: &Figures) -> &Comparison {
    match &figures.comparison {
        Some(comparison) => comparison,
        None => unreachable!("a control covers a case"),
    }
}

fn with(controls: Vec<RunControl>, run: Run) -> Run {
    Run { controls, ..run }
}

#[test]
fn a_named_control_is_one_case_however_many_it_covers() {
    let run = with(vec![named("k", &TEN)], plain(fixed(4), 10));
    let scores = TEN.map(|id| (id, &[P][..]));
    let mut written = Written::new(&run);
    for id in TEN {
        written = written.trials(id, &[F, F, P, P]);
    }
    for _ in 0..4 {
        written = written.play("k", PlayedFor::Control(1), true, &scores);
    }
    let figures = of(&written.done());
    let comparison = compared(&figures);
    assert_eq!(comparison.cases, TEN);
    assert!(comparison.is_shared);
    let control = rate_of(&comparison.control.found);
    assert_eq!((control.counted, control.out_of), (0, 40));
    assert_eq!((control.of, control.cases), (Counted::Trials, 1));
    assert!((control.cases_interval.upper - 0.975).abs() < 1e-12);
    assert_eq!(comparison.control.counts, counts([40, 0, 0, 0, 0], 0));
    let eval = rate_of(&comparison.eval.found);
    assert_eq!((eval.counted, eval.out_of, eval.cases), (20, 40, 10));
    // Forty readings of four replies aren't forty trials.
    assert_eq!(
        (eval.trials_interval, control.trials_interval),
        (None, None)
    );
    assert_eq!(comparison.sign_test, None);
}

#[test]
fn both_sides_are_over_the_cases_that_a_control_covers() {
    let run = with(vec![generated(&["b", "c"])], plain(fixed(2), 3));
    let written = Written::new(&run)
        .trials("a", &[F, F])
        .trials("b", &[F, P])
        .controls("b", &[P, F])
        .trials("c", &[P, P])
        .controls("c", &[P, I]);
    let figures = of(&written.done());
    assert_eq!(rate_of(&figures.eval.found).out_of, 6);
    let comparison = compared(&figures);
    assert_eq!(comparison.cases, ["b", "c"]);
    // Each of the two has a control case of its own.
    assert!(!comparison.is_shared);
    let eval = rate_of(&comparison.eval.found);
    assert_eq!((eval.counted, eval.out_of, eval.cases), (1, 4, 2));
    let control = rate_of(&comparison.control.found);
    assert_eq!((control.counted, control.out_of, control.cases), (1, 3, 2));
    let bounds = control.if_incomplete.unwrap();
    assert_eq!((bounds.had_passed, bounds.had_failed), (0.25, 0.5));
    assert_eq!(comparison.sign_test, Some(SignTest::TooFew));
}

#[test]
fn a_pass_rate_is_compared_by_what_passed() {
    let run = Run {
        metric: Metric::PassRate,
        ..with(vec![generated(&["a"])], plain(fixed(4), 1))
    };
    let written = Written::new(&run).trials("a", &[P, P, P, F]);
    let figures = of(&written.controls("a", &[F, F, P, F]).done());
    let comparison = compared(&figures);
    assert_eq!(rate_of(&comparison.eval.found).rate, 0.75);
    assert_eq!(rate_of(&comparison.control.found).rate, 0.25);
}

#[test]
fn nothing_is_compared_where_no_control_is_played() {
    let argued = RunControl {
        kind: Control::Argued,
        made: BTreeMap::new(),
        ..generated(&["a"])
    };
    for controls in [vec![], vec![argued], vec![named("k", &[])]] {
        let run = with(controls, plain(fixed(1), 1));
        let figures = of(&Written::new(&run).trials("a", &[F]).done());
        assert_eq!(figures.comparison, None);
    }
}

#[test]
fn each_control_case_counts_once_and_only_when_it_has_something_in_the_rate() {
    // Two named controls ask one question, and the generated ones two.
    let controls = vec![
        generated(&["a", "b"]),
        named("k", &["c"]),
        named("k", &["d"]),
        named("a", &["e"]),
    ];
    let run = with(controls, plain(fixed(1), 5));
    let mut written = ["a", "b", "c", "d", "e"]
        .iter()
        .fold(Written::new(&run), |it, id| it.trials(id, &[F]))
        .controls("a", &[P])
        .controls("b", &[P]);
    for (position, played, covered) in [(2, "k", "c"), (3, "k", "d"), (4, "a", "e")] {
        let its = PlayedFor::Control(position);
        written = written.play(played, its, true, &[(covered, &[P])]);
    }
    let figures = of(&written.done());
    let control = rate_of(&compared(&figures).control.found);
    assert_eq!((control.out_of, control.cases), (5, 4));

    // Twenty generated ones, of which ten only had errors.
    let ids: Vec<String> = ('a'..='t').map(|id| id.to_string()).collect();
    let covers: Vec<&str> = ids.iter().map(|id| &**id).collect();
    let run = with(vec![generated(&covers)], plain(fixed(1), 20));
    let written = covers
        .iter()
        .enumerate()
        .fold(Written::new(&run), |it, (at, id)| {
            let came = if at < 10 { P } else { I };
            it.trials(id, &[F]).controls(id, &[came])
        });
    let figures = of(&written.done());
    let control = rate_of(&compared(&figures).control.found);
    assert_eq!((control.out_of, control.cases), (10, 10));
    assert!((control.cases_interval.upper - 0.308).abs() < 0.001);
}

#[test]
fn a_side_with_only_incomplete_trials_has_no_rate() {
    for stopping in [fixed(2), first_success(2)] {
        let run = with(vec![generated(&["a"])], plain(stopping, 1));
        let written = || Written::new(&run);
        let figures = of(&written().trials("a", &[F]).controls("a", &[I]).cut_off());
        let comparison = compared(&figures);
        assert_eq!(comparison.control.found, Found::NoScoredTrial);
        let figures = of(&written().trials("a", &[I, I]).cut_off());
        let comparison = compared(&figures);
        assert_eq!(comparison.eval.found, Found::NoScoredTrial);
        // A control needs as many trials as its case.
        assert_eq!(comparison.control.counts, counts([0, 0, 2, 0, 0], 2));
    }
}

#[test]
fn a_missing_trial_of_a_control_is_incomplete_for_each_case_that_it_covers() {
    let run = with(vec![named("k", &["a", "b"])], plain(fixed(3), 2));
    let written = Written::new(&run).trials("a", &[P]).play(
        "k",
        PlayedFor::Control(1),
        true,
        &[("a", &[P]), ("b", &[F])],
    );
    let figures = of(&written.ended(Why::Interrupted));
    let comparison = compared(&figures);
    assert_eq!(comparison.control.counts, counts([1, 1, 4, 0, 0], 4));
    assert!(comparison.is_shared);
}

#[test]
fn two_named_controls_with_one_control_case_are_missing_their_own_trials() {
    let controls = vec![named("k", &["a"]), named("k", &["b"])];
    let run = with(controls, plain(fixed(3), 3));
    let written = Written::new(&run).trials("a", &[P, P]).trials("c", &[P]);
    let written = written.play("k", PlayedFor::Control(1), true, &[("a", &[P])]);
    let figures = of(&written.cut_off());
    let comparison = compared(&figures);
    assert_eq!(comparison.cases, ["a", "b"]);
    // They share the control case, and neither trial counts for both.
    assert!(!comparison.is_shared);
    assert_eq!(comparison.eval.counts, counts([2, 0, 4, 0, 0], 4));
    assert_eq!(comparison.control.counts, counts([1, 0, 5, 0, 0], 5));
}

#[test]
fn a_cost_that_fails_on_both_sides_shows_on_both() {
    let ids: Vec<String> = ('A'..='T').map(|id| id.to_string()).collect();
    let covers: Vec<&str> = ids.iter().map(|id| &**id).collect();
    let mut cases: Vec<_> = ids.iter().map(|id| case(id, &[CODE, COST])).collect();
    cases.push(reference_case("r"));
    let run = with(vec![generated(&covers)], run(fixed(2), cases));
    for (cost, expected) in [(F, 1.0), (Out, 0.0)] {
        let mut written = Written::new(&run);
        for id in &covers {
            for _ in 0..2 {
                written = written.trial(id, &[P, cost]);
                written = written.play(id, PlayedFor::Control(1), true, &[(id, &[P, cost])]);
            }
        }
        let figures = of(&written.done());
        let comparison = compared(&figures);
        assert_eq!(rate_of(&comparison.eval.found).rate, expected);
        assert_eq!(rate_of(&comparison.control.found).rate, expected);
        assert_eq!(comparison.eval.counts, comparison.control.counts);
    }
}

#[test]
fn what_one_side_left_out_is_left_out_of_the_other() {
    let cases = vec![case("a", &[CODE, COST]), reference_case("r")];
    let run = with(vec![generated(&["a"])], run(fixed(1), cases));
    let written = Written::new(&run).trial("a", &[P, F]);
    let control = PlayedFor::Control(1);
    let figures = of(&written.play("a", control, true, &[("a", &[P, Out])]).done());
    let comparison = compared(&figures);
    assert_eq!(rate_of(&comparison.eval.found).rate, 0.0);
    assert_eq!(rate_of(&comparison.control.found).rate, 0.0);
}

#[test]
fn a_covered_case_with_no_outcome_is_named_on_both_sides() {
    let cases = vec![case("a", &[PERSON]), case("b", &[CODE])];
    let controls = vec![named("k", &["a", "b"]), generated(&["a"])];
    let run = with(controls, run(fixed(1), cases));
    let scores: [(&str, &[Came]); 2] = [("a", &[Out]), ("b", &[P])];
    let written = Written::new(&run)
        .trial("a", &[Out])
        .trial("b", &[F])
        .play("k", PlayedFor::Control(1), true, &scores)
        .play("a", PlayedFor::Control(2), true, &scores[..1]);
    let figures = of(&written.done());
    let comparison = compared(&figures);
    for (side, trials) in [(&comparison.eval, 1), (&comparison.control, 2)] {
        assert_eq!(side.no_outcome_in, ["a"]);
        assert_eq!(side.counts.no_outcome, trials);
        assert_eq!(rate_of(&side.found).out_of, 1);
    }
}

#[test]
fn cases_with_no_outcome_are_in_the_order_of_the_run_on_both_sides() {
    let cases = vec![case("a", &[PERSON]), case("b", &[PERSON])];
    let run = with(
        vec![named("k", &["b"]), named("l", &["a"])],
        run(fixed(1), cases),
    );
    let figures = of(&Written::new(&run).cut_off());
    let comparison = compared(&figures);
    assert_eq!(comparison.eval.no_outcome_in, ["a", "b"]);
    assert_eq!(comparison.control.no_outcome_in, ["a", "b"]);
}

#[test]
fn trials_that_were_set_aside_are_outside_the_comparison_too() {
    let stopping = Stopping::UntilReached {
        reached_trials: 2,
        spare_trials: 1,
    };
    let run = with(vec![generated(&["a"])], plain(stopping, 1));
    let written = Written::new(&run).trials("a", &[F]).set_aside("a");
    let figures = of(&written.trials("a", &[P]).controls("a", &[P, P]).done());
    let comparison = compared(&figures);
    assert_eq!(comparison.eval.counts, counts([1, 1, 0, 1, 0], 0));
    assert_eq!(comparison.control.counts, counts([2, 0, 0, 0, 0], 0));
}

#[test]
fn under_first_success_both_sides_are_shares_of_covered_cases() {
    let controls = vec![named("k", &["a", "b", "c"])];
    let run = with(controls, plain(first_success(2), 3));
    let control = PlayedFor::Control(1);
    // It fails for `a`, passes for `b` and is incomplete for `c`.
    let one: [(&str, &[Came]); 3] = [("a", &[P]), ("b", &[P]), ("c", &[P])];
    let two: [(&str, &[Came]); 3] = [("a", &[F]), ("b", &[P]), ("c", &[Came::Lost])];
    let written = Written::new(&run)
        .trials("a", &[F])
        .play("k", control, true, &one)
        .trials("b", &[P, F])
        .trials("c", &[P, P])
        .play("k", control, true, &two);
    let figures = of(&written.cut_off());
    let comparison = compared(&figures);
    let eval = rate_of(&comparison.eval.found);
    assert_eq!((eval.of, eval.counted, eval.out_of), (Counted::Cases, 2, 3));
    let control = rate_of(&comparison.control.found);
    assert_eq!(control.of, Counted::Cases);
    assert_eq!((control.counted, control.out_of, control.cases), (1, 2, 1));
    let bounds = control.if_incomplete.unwrap();
    assert!(is_near(bounds.had_passed, 1.0 / 3.0) && is_near(bounds.had_failed, 2.0 / 3.0));
}

#[test]
fn under_first_success_a_control_case_that_is_not_complete_is_not_counted() {
    let run = with(vec![generated(&["a", "b"])], plain(first_success(2), 2));
    let written = Written::new(&run)
        .trials("a", &[P, P])
        .controls("a", &[P, P])
        .trials("b", &[P, P])
        .controls("b", &[P, I]);
    let figures = of(&written.done());
    let control = rate_of(&compared(&figures).control.found);
    assert_eq!((control.counted, control.out_of, control.cases), (0, 1, 1));
}

#[test]
fn without_a_recorded_stopping_rule_neither_side_has_a_rate() {
    let run = with(vec![generated(&["a"])], plain(fixed(1), 1));
    let written = Written::new(&run).trials("a", &[F]).controls("a", &[P]);
    let mut records = written.done();
    records.run.stopping = NotRecorded;
    let figures = of(&records);
    let comparison = compared(&figures);
    assert_eq!(comparison.control.found, Found::StoppingRuleNotRecorded);
    assert_eq!(comparison.control.counts.missing, NotRecorded);
    assert_eq!(
        comparison.sign_test,
        Some(SignTest::StoppingRuleNotRecorded)
    );
}
