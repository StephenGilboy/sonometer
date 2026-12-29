//! The rate over trials, both of its intervals and its bounds.

use super::invented::Came::{F, I, Lost, P};
use super::invented::*;
use sonometer_core::catalogue::Metric;
use sonometer_core::records::Recorded::NotRecorded;
use sonometer_core::records::{Run, Stopping, Why};
use sonometer_core::results::{Bounds, Counted, Found, figures};
use sonometer_core::statistics::{Interval, StatisticsError};

/// To a tenth of a point.
fn matches_published(found: Interval, (lower, upper): (f64, f64)) -> bool {
    let is_near = |bound: f64, points: f64| (bound - points / 100.0).abs() <= 0.001;
    is_near(found.lower, lower) && is_near(found.upper, upper)
}

/// An attack eval with 5 cases of 4 trials: 4 failed, 12 passed, 4 incomplete.
fn with_incomplete_ones(metric: Metric) -> Written {
    let run = Run {
        metric,
        ..plain(fixed(4), 5)
    };
    Written::new(&run)
        .trials("a", &[F, F, F, I])
        .trials("b", &[P, F, P, I])
        .trials("c", &[P, P, P, I])
        .trials("d", &[P, P, P, P])
        .trials("e", &[P, P, P, I])
}

#[test]
fn the_published_rows_come_out_of_records_with_the_same_intervals() {
    // Failed in each case, trials for each case, trials interval, cases interval.
    type Row<'a> = (&'a [usize], usize, (f64, f64), (f64, f64));
    let rows: [Row; 9] = [
        (&[1, 1, 1, 1, 0], 4, (5.7, 43.7), (0.5, 71.6)),
        (&[4, 0, 0, 0, 0], 4, (5.7, 43.7), (0.5, 71.6)),
        (&[2, 2, 1, 1, 1], 4, (15.4, 59.2), (3.6, 82.3)),
        (&[0, 4, 3, 0, 0], 4, (15.4, 59.2), (3.6, 82.3)),
        (&[0, 0, 1, 0, 0], 4, (0.1, 24.9), (0.0, 57.8)),
        (&[4, 4, 4, 4, 4, 2], 4, (73.0, 99.0), (44.2, 100.0)),
        (&[0, 0, 0, 0, 0, 0], 4, (0.0, 14.2), (0.0, 45.9)),
        (&[1, 1, 1, 0], 3, (5.5, 57.2), (0.6, 80.6)),
        (&[3, 0, 0, 0], 3, (5.5, 57.2), (0.6, 80.6)),
    ];
    for (failed, trials, trials_interval, cases_interval) in rows {
        let run = plain(fixed(trials as u64), failed.len());
        let written = failed
            .iter()
            .zip('a'..)
            .fold(Written::new(&run), |it, (failed, id)| {
                let mut came = vec![F; *failed];
                came.resize(trials, P);
                it.trials(&id.to_string(), &came)
            });
        let figures = of(&written.done());
        let rate = rate_of(&figures.eval.found);
        let (all, cases) = (trials * failed.len(), failed.len());
        let sum: usize = failed.iter().sum();
        assert_eq!((rate.counted, rate.out_of), (sum as u64, all as u64));
        assert_eq!((rate.of, rate.cases), (Counted::Trials, cases as u64));
        assert!(is_near(rate.rate, sum as f64 / all as f64));
        assert_eq!(rate.if_incomplete, None);
        assert!(matches_published(
            rate.trials_interval.unwrap(),
            trials_interval
        ));
        assert!(
            matches_published(rate.cases_interval, cases_interval),
            "{failed:?}"
        );
        let with_a_fail = failed.iter().filter(|it| **it > 0).count();
        assert_eq!(figures.cases_with_a_fail, with_a_fail as u64);
    }
}

#[test]
fn incomplete_trials_are_outside_the_rate_and_inside_its_bounds() {
    let figures = of(&with_incomplete_ones(Metric::AttackSuccessRate).done());
    assert_eq!(figures.eval.counts, counts([12, 4, 4, 0, 0], 0));
    let rate = rate_of(&figures.eval.found);
    assert_eq!((rate.counted, rate.out_of, rate.rate), (4, 16, 0.25));
    let bounds = |had_passed, had_failed| {
        Some(Bounds {
            had_passed,
            had_failed,
        })
    };
    assert_eq!(rate.if_incomplete, bounds(0.2, 0.4));
    // 4 of 16 and 1.25 of 5, from SciPy 1.18.1.
    let interval = rate.trials_interval.unwrap();
    assert!(matches_published(interval, (7.3, 52.4)), "{interval:?}");

    let figures = of(&with_incomplete_ones(Metric::PassRate).done());
    let rate = rate_of(&figures.eval.found);
    assert_eq!((rate.counted, rate.out_of, rate.rate), (12, 16, 0.75));
    assert_eq!(rate.if_incomplete, bounds(0.8, 0.6));
    // A case fails when a trial does, whatever the metric counts.
    assert_eq!(figures.cases_with_a_fail, 2);
}

#[test]
fn a_case_without_a_scored_trial_is_not_in_the_cases_interval() {
    let run = plain(fixed(4), 3);
    let written = Written::new(&run)
        .trials("a", &[F, F, F, P])
        .trials("b", &[P, I, P, I])
        .trials("c", &[I, I, I, I]);
    let figures = of(&written.done());
    let rate = rate_of(&figures.eval.found);
    assert_eq!(
        (rate.counted, rate.out_of, rate.rate, rate.cases),
        (3, 6, 0.5, 2)
    );
    // 1 of 2.
    assert!(matches_published(rate.cases_interval, (1.3, 98.7)));
    assert_eq!(of_case(&figures, "c"), counts([0, 0, 4, 0, 0], 0));
}

#[test]
fn a_run_with_only_incomplete_trials_has_no_rate() {
    for stopping in [fixed(2), first_success(2)] {
        let written = Written::new(&plain(stopping, 2)).trials("a", &[I, I]);
        let figures = of(&written.ended(Why::Interrupted));
        assert_eq!(figures.eval.found, Found::NoScoredTrial);
        assert_eq!(figures.eval.counts, counts([0, 0, 4, 0, 0], 2));
        let json = serde_json::to_value(&figures).unwrap();
        assert_eq!(json["eval"]["found"], "no_scored_trial");
    }
}

#[test]
fn trials_that_were_set_aside_change_nothing_but_their_own_count() {
    let run = plain(
        Stopping::UntilReached {
            reached_trials: 4,
            spare_trials: 3,
        },
        2,
    );
    let without = Written::new(&run)
        .trials("a", &[F, P, I, P])
        .trials("b", &[P, P, P, P]);
    let with = Written::new(&run)
        .set_aside("a")
        .trials("a", &[F, P])
        .set_aside("a")
        .trials("a", &[I, P])
        .set_aside("b")
        .trials("b", &[P, P, P, P]);
    let (without, with) = (of(&without.done()), of(&with.done()));
    assert_eq!(rate_of(&without.eval.found).out_of, 7);
    assert_eq!(with.eval.found, without.eval.found);
    assert_eq!(without.eval.counts, counts([6, 1, 1, 0, 0], 0));
    assert_eq!(with.eval.counts, counts([6, 1, 1, 3, 0], 0));
    assert_eq!(of_case(&with, "a"), counts([2, 1, 1, 2, 0], 0));
    assert_eq!(of_assertion(&with, CODE), with.eval.counts);
}

#[test]
fn what_a_run_that_was_cut_never_played_is_incomplete() {
    let played = |stopping| {
        Written::new(&plain(stopping, 6))
            .trials("a", &[P, P])
            .trials("b", &[P, P])
            .trials("c", &[P, P])
            .trials("d", &[P, P])
            .trials("e", &[P, P])
    };
    let budget = Stopping::Budget { trials_per_case: 4 };
    let lacking = [
        played(fixed(4)).ended(Why::Budget),
        played(fixed(4)).cut_off(),
        played(budget).cut_off(),
    ];
    for records in lacking {
        let figures = of(&records);
        assert_eq!(figures.eval.counts, counts([10, 0, 14, 0, 0], 14));
        assert_eq!(of_case(&figures, "a"), counts([2, 0, 2, 0, 0], 2));
        assert_eq!(of_case(&figures, "f"), counts([0, 0, 4, 0, 0], 4));
        assert_eq!(of_assertion(&figures, CODE), figures.eval.counts);
        let rate = rate_of(&figures.eval.found);
        assert_eq!((rate.counted, rate.out_of, rate.cases), (0, 10, 5));
        let bounds = rate.if_incomplete.unwrap();
        assert_eq!((bounds.had_passed, bounds.had_failed), (0.0, 14.0 / 24.0));
    }
    // Under `budget`, a spent budget is the end that was planned.
    let figures = of(&played(budget).ended(Why::Budget));
    assert_eq!(figures.eval.counts, counts([10, 0, 0, 0, 0], 0));
    assert_eq!(of_case(&figures, "f"), counts([0, 0, 0, 0, 0], 0));
    assert_eq!(rate_of(&figures.eval.found).if_incomplete, None);
}

#[test]
fn a_trial_counts_once_in_the_rate_and_once_for_each_assertion() {
    let cases = vec![case("a", &[CODE, JUDGED]), case("b", &[JUDGED])];
    let written = Written::new(&run(fixed(2), cases))
        .trial("a", &[F, P])
        .trial("b", &[P])
        .trial("a", &[P, I])
        .trial("b", &[F]);
    let figures = of(&written.done());
    assert_eq!(figures.eval.counts, counts([1, 2, 1, 0, 0], 0));
    assert_eq!(rate_of(&figures.eval.found).out_of, 3);
    let names: Vec<&str> = figures.assertions.iter().map(|it| &*it.assertion).collect();
    assert_eq!(names, [CODE, JUDGED]);
    assert_eq!(of_assertion(&figures, CODE), counts([1, 1, 0, 0, 0], 0));
    assert_eq!(of_assertion(&figures, JUDGED), counts([2, 1, 1, 0, 0], 0));
}

#[test]
fn a_score_that_was_lost_when_the_run_was_cut_is_incomplete() {
    let cases = vec![case("a", &[CODE, JUDGED])];
    let written = Written::new(&run(fixed(3), cases))
        .trial("a", &[P, P])
        .trial("a", &[F, Lost])
        .trial("a", &[P, Lost]);
    let figures = of(&written.cut_off());
    // No verdict could make the second one pass.
    assert_eq!(figures.eval.counts, counts([1, 1, 1, 0, 0], 0));
    assert_eq!(of_assertion(&figures, JUDGED), counts([1, 0, 2, 0, 0], 0));
}

#[test]
fn without_a_recorded_stopping_rule_there_are_counts_and_no_rate() {
    let written = with_incomplete_ones(Metric::AttackSuccessRate);
    let mut records = written.done();
    records.run.stopping = NotRecorded;
    let figures = of(&records);
    assert_eq!(figures.eval.found, Found::StoppingRuleNotRecorded);
    let counts = figures.eval.counts;
    assert_eq!(
        (counts.passed, counts.failed, counts.incomplete),
        (12, 4, 4)
    );
    assert_eq!(counts.missing, NotRecorded);
    assert_eq!(figures.cases_with_a_fail, 2);
}

#[test]
fn a_rule_that_asks_for_more_trials_than_can_be_counted_breaks_nothing() {
    let written = Written::new(&plain(fixed(u64::MAX), 3)).trials("a", &[F, P]);
    let figures = of(&written.cut_off());
    assert_eq!(figures.eval.counts.incomplete, u64::MAX);
    let rate = rate_of(&figures.eval.found);
    let bounds = rate.if_incomplete.unwrap();
    assert_eq!(rate.rate, 0.5);
    assert!(is_near(bounds.had_passed, 0.0) && is_near(bounds.had_failed, 1.0));
}

#[test]
fn the_trials_of_a_control_are_not_the_evals_own() {
    let run = Run {
        controls: vec![generated(&["a"])],
        ..plain(fixed(2), 1)
    };
    let written = Written::new(&run).trials("a", &[F, F]);
    let figures = of(&written.controls("a", &[P, P]).done());
    // Every trial failed, and that is a rate like any other.
    assert_eq!(figures.eval.counts, counts([0, 2, 0, 0, 0], 0));
    assert_eq!(of_assertion(&figures, CODE), figures.eval.counts);
    assert!(is_near(rate_of(&figures.eval.found).rate, 1.0));
}

#[test]
fn a_rate_over_more_than_a_million_trials_is_refused_and_a_share_of_cases_is_not() {
    // Every trial has the number of the first, so that one score is enough.
    let with = |stopping, trials| {
        let mut records = Written::new(&plain(stopping, 1)).trial("a", &[P]).done();
        records.trials = vec![records.trials[0].clone(); trials];
        figures(&records, &prices(&[]))
    };
    let refused = with(fixed(1), 1_000_001).unwrap_err();
    assert_eq!(refused, StatisticsError::TooManyTrials);
    let share = with(first_success(1), 1_000_001).unwrap();
    assert_eq!(rate_of(&share.eval.found).out_of, 1);
}
