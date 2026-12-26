//! The answers of `sonometer plan`, and what it refuses.

mod terms;

use serde_json::json;
use sonometer_core::plan::{PlanError, Reply, cases_needed, intervals};
use sonometer_core::statistics::{self, StatisticsError};

const CASES_NOT_WHOLE: &str = "The number of cases must be a whole number.";
const TRIALS_NOT_WHOLE: &str = "The number of trials for each case must be a whole number.";

/// An interval as JSON text, from the figures themselves.
fn written(interval: statistics::Interval) -> String {
    format!(
        r#"{{"lower":{},"upper":{}}}"#,
        json!(interval.lower),
        json!(interval.upper)
    )
}

#[test]
fn the_intervals_for_a_rate_cross_as_exactly_these_fields() {
    let both = statistics::intervals(5, 4, 0.2).unwrap();
    assert_eq!(
        serde_json::to_string(&intervals(5.0, 4.0, Some(0.2)).unwrap()).unwrap(),
        format!(
            r#"{{"format":1,"cases":5,"trials":4,"rate":0.2,"trials_interval":{},"cases_interval":{}}}"#,
            written(both.trials),
            written(both.cases)
        )
    );
}

#[test]
fn without_a_rate_the_intervals_are_for_a_rate_of_0() {
    let both = statistics::intervals(6, 4, 0.0).unwrap();
    let answer = intervals(6.0, 4.0, None).unwrap();
    assert_eq!(answer.rate, 0.0);
    assert_eq!(answer.trials_interval, both.trials);
    assert_eq!(answer.cases_interval, both.cases);
    assert_eq!(intervals(6.0, 4.0, Some(0.0)).unwrap(), answer);
}

#[test]
fn a_rate_of_minus_zero_is_0() {
    let answer = intervals(6.0, 4.0, Some(-0.0)).unwrap();
    assert!(answer.rate.is_sign_positive());
}

#[test]
fn the_cases_needed_cross_as_exactly_these_fields() {
    assert_eq!(
        serde_json::to_string(&cases_needed(25.0).unwrap()).unwrap(),
        r#"{"format":1,"width":25.0,"cases_needed":13}"#
    );
}

#[test]
fn cases_and_trials_must_be_whole_numbers() {
    for not_whole in [0.5, 1.5, -1.5, f64::NAN, f64::INFINITY] {
        assert_eq!(
            intervals(not_whole, 4.0, None),
            Err(PlanError::CasesNotWhole),
            "{not_whole} cases"
        );
        assert_eq!(
            intervals(5.0, not_whole, None),
            Err(PlanError::TrialsNotWhole),
            "{not_whole} trials"
        );
    }
    for whole in [1.0, 2.0] {
        assert_eq!(intervals(whole, 4.0, None).unwrap().cases, whole as u64);
        assert_eq!(intervals(5.0, whole, None).unwrap().trials, whole as u64);
    }
}

#[test]
fn a_number_outside_the_limits_is_refused_for_the_reason_the_statistics_give() {
    let refused = |cases, trials, rate| intervals(cases, trials, rate).unwrap_err();
    for none in [0.0, -1.0, -1e300] {
        assert_eq!(refused(none, 4.0, None), StatisticsError::NoCases.into());
        assert_eq!(refused(5.0, none, None), StatisticsError::NoTrials.into());
    }
    assert_eq!(
        refused(1e300, 1.0, None),
        StatisticsError::TooManyTrials.into()
    );
    assert_eq!(
        refused(5.0, 4.0, Some(1.2)),
        StatisticsError::RateOutOfRange.into()
    );
    assert_eq!(
        cases_needed(0.0),
        Err(StatisticsError::WidthOutOfRange.into())
    );
}

#[test]
fn each_refusal_is_one_plain_sentence() {
    let sentences = [
        (PlanError::CasesNotWhole, CASES_NOT_WHOLE),
        (PlanError::TrialsNotWhole, TRIALS_NOT_WHOLE),
        (
            StatisticsError::RateOutOfRange.into(),
            "The rate must be from 0 to 1.",
        ),
    ];
    for (error, sentence) in sentences {
        assert_eq!(error.to_string(), sentence);
        terms::assert_plain(sentence);
    }
}

#[test]
fn a_reply_is_an_answer_or_the_sentence_that_says_why_not() {
    let answer = cases_needed(25.0);
    assert_eq!(
        serde_json::to_value(Reply::from(answer)).unwrap(),
        json!({ "answer": answer.unwrap() })
    );
    assert_eq!(
        serde_json::to_value(Reply::from(intervals(1.5, 4.0, None))).unwrap(),
        json!({ "refused": CASES_NOT_WHOLE })
    );
}
