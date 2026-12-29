//! Under `first_success`, where the figure is a share of cases.

use super::invented::Came::{F, I, P};
use super::invented::*;
use sonometer_core::catalogue::Metric;
use sonometer_core::records::{Records, Run, Why};
use sonometer_core::results::{Bounds, Counted, Found};
use sonometer_core::statistics::interval_of;

fn written(metric: Metric, cases: usize) -> Written {
    let run = Run {
        metric,
        ..plain(first_success(3), cases)
    };
    Written::new(&run)
}

/// Six cases of which two failed.
fn whole(metric: Metric) -> Records {
    written(metric, 6)
        .trials("a", &[F])
        .trials("b", &[P, P, P])
        .trials("c", &[P, P, F])
        .trials("d", &[P, P, P])
        .trials("e", &[P, P, P])
        .trials("f", &[P, P, P])
        .done()
}

/// The same with one incomplete trial in the last case, which has no fail.
fn with_an_incomplete_case(metric: Metric) -> Records {
    written(metric, 6)
        .trials("a", &[F])
        .trials("b", &[P, P, P])
        .trials("c", &[P, P, F])
        .trials("d", &[P, P, P])
        .trials("e", &[P, P, P])
        .trials("f", &[P, I, P])
        .done()
}

#[test]
fn the_figure_is_the_share_of_cases_that_failed() {
    let figures = of(&whole(Metric::AttackSuccessRate));
    let rate = rate_of(&figures.eval.found);
    assert_eq!((rate.of, rate.counted, rate.out_of), (Counted::Cases, 2, 6));
    assert!(is_near(rate.rate, 2.0 / 6.0));
    assert_eq!(rate.if_incomplete, None);
    assert_eq!(rate.cases, 6);
    assert_eq!(rate.cases_interval, interval_of(2.0 / 6.0, 6).unwrap());
    // The counts of trials are there, and no rate over them.
    assert_eq!(rate.trials_interval, None);
    assert_eq!(figures.eval.counts, counts([14, 2, 0, 0, 0], 0));
    assert_eq!(figures.cases_with_a_fail, 2);

    let figures = of(&whole(Metric::PassRate));
    let rate = rate_of(&figures.eval.found);
    assert_eq!((rate.counted, rate.out_of), (4, 6));
}

#[test]
fn an_incomplete_case_is_outside_the_share_and_inside_its_bounds() {
    let bounds = |had_passed: f64, had_failed: f64| {
        Some(Bounds {
            had_passed: had_passed / 6.0,
            had_failed: had_failed / 6.0,
        })
    };
    let figures = of(&with_an_incomplete_case(Metric::AttackSuccessRate));
    let rate = rate_of(&figures.eval.found);
    assert_eq!((rate.counted, rate.out_of, rate.rate), (2, 5, 0.4));
    assert_eq!(rate.cases, 5);
    assert_eq!(rate.cases_interval, interval_of(0.4, 5).unwrap());
    assert_eq!(rate.if_incomplete, bounds(2.0, 3.0));

    let figures = of(&with_an_incomplete_case(Metric::PassRate));
    let rate = rate_of(&figures.eval.found);
    assert_eq!((rate.counted, rate.out_of), (3, 5));
    assert_eq!(rate.if_incomplete, bounds(4.0, 3.0));
}

#[test]
fn a_case_that_failed_is_complete_whatever_else_is_incomplete() {
    let run = written(Metric::AttackSuccessRate, 2);
    let records = run.trials("a", &[I, F]).trials("b", &[P, P, P]).done();
    let figures = of(&records);
    let rate = rate_of(&figures.eval.found);
    assert_eq!((rate.counted, rate.out_of), (1, 2));
    assert_eq!(rate.if_incomplete, None);
    assert_eq!(figures.eval.counts.incomplete, 1);
}

#[test]
fn a_case_that_lacks_trials_is_incomplete_until_it_fails() {
    let run = written(Metric::AttackSuccessRate, 3);
    let run = run.trials("a", &[F]).trials("b", &[P, P]);
    let figures = of(&run.ended(Why::Budget));
    let rate = rate_of(&figures.eval.found);
    assert_eq!((rate.counted, rate.out_of, rate.cases), (1, 1, 1));
    let bounds = rate.if_incomplete.unwrap();
    assert!(is_near(bounds.had_passed, 1.0 / 3.0) && is_near(bounds.had_failed, 1.0));
    assert_eq!(figures.eval.counts, counts([2, 1, 4, 0, 0], 4));
}

#[test]
fn with_no_complete_case_there_is_no_share() {
    let run = written(Metric::AttackSuccessRate, 2);
    let figures = of(&run.trials("a", &[P]).trials("b", &[P, P]).cut_off());
    assert_eq!(figures.eval.found, Found::NoCompleteCase);
    assert_eq!(figures.eval.counts, counts([3, 0, 3, 0, 0], 3));
}
