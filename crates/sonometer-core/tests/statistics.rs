//! The figures every other mention of a rate relies on.

mod terms;

use sonometer_core::statistics::{StatisticsError, cases_needed, interval_of, intervals};

const TENTH_OF_A_POINT: f64 = 0.001;
const BILLIONTH: f64 = 1e-9;

/// A figure as published, in points, against a bound from 0 to 1.
fn matches_published(bound: f64, points: f64) -> bool {
    (bound - points / 100.0).abs() <= TENTH_OF_A_POINT
}

/// The width of the cases interval for this many cases, when nothing fails.
fn width_in_points(cases: u64) -> f64 {
    intervals(cases, 1, 0.0).map_or(f64::NAN, |both| both.cases.upper * 100.0)
}

#[test]
fn the_published_intervals_are_matched_to_a_tenth_of_a_point() {
    // Counted, trials for each case, cases, trials interval, cases interval.
    let rows = [
        (4.0, 4, 5, (5.7, 43.7), (0.5, 71.6)),
        (7.0, 4, 5, (15.4, 59.2), (3.6, 82.3)),
        (1.0, 4, 5, (0.1, 24.9), (0.0, 57.8)),
        (22.0, 4, 6, (73.0, 99.0), (44.2, 100.0)),
        (0.0, 4, 6, (0.0, 14.2), (0.0, 45.9)),
        (3.0, 3, 4, (5.5, 57.2), (0.6, 80.6)),
    ];
    for (counted, trials_per_case, cases, trials_interval, cases_interval) in rows {
        let rate = counted / (cases * trials_per_case) as f64;
        let both = intervals(cases, trials_per_case, rate).unwrap();
        for (found, published) in [(both.trials, trials_interval), (both.cases, cases_interval)] {
            assert!(
                matches_published(found.lower, published.0)
                    && matches_published(found.upper, published.1),
                "{counted} counted, {cases} cases: {found:?}, published {published:?}"
            );
        }
    }
}

#[test]
fn the_published_upper_bounds_when_nothing_fails_are_matched_to_a_tenth_of_a_point() {
    let rows = [
        (5, 52.2),
        (6, 45.9),
        (10, 30.8),
        (12, 26.5),
        (13, 24.7),
        (20, 16.8),
        (30, 11.6),
    ];
    for (cases, published) in rows {
        let found = intervals(cases, 4, 0.0).unwrap().cases;
        assert!(
            matches_published(found.upper, published),
            "{cases} cases: {found:?}"
        );
    }
}

#[test]
fn when_nothing_fails_the_upper_bound_is_the_exact_formula() {
    for cases in [1, 2, 13, 999, 500_000, 999_999, 1_000_000] {
        let found = intervals(cases, 1, 0.0).unwrap().cases.upper;
        let exact = 1.0 - 0.025_f64.powf(1.0 / cases as f64);
        assert!(
            (found - exact).abs() < 1e-15,
            "{cases} cases: {found}, not {exact}"
        );
    }
}

/// Worked out with SciPy 1.18.1 (`betaincinv`). The rows up to 9,999 trials were
/// checked again with mpmath at 40 digits.
#[rustfmt::skip]
const REFERENCE: [(u64, f64, f64, f64); 25] = [
    (1, 0.5, 0.000385580981, 0.999614419019),
    (1, 0.001, 0.000000000000, 0.975116723534),
    (1, 0.999, 0.024883276466, 1.000000000000),
    (2, 0.25, 0.000216908470, 0.939169724080),
    (2, 0.5, 0.012579117093, 0.987420882907),
    (7, 0.14285714285714285, 0.003610296862, 0.578723197043),
    (7, 0.33, 0.053296929726, 0.744914093865),
    (7, 0.999, 0.588978000800, 1.000000000000),
    (100, 0.01, 0.000253146033, 0.054459385392),
    (100, 0.015, 0.001081101709, 0.062605848785),
    (100, 0.5, 0.398321129503, 0.601678870497),
    (100, 0.987, 0.940601492490, 0.999320127590),
    (100, 1.0, 0.963783307355, 1.000000000000),
    (9_999, 0.0001, 0.000002530978, 0.000557075352),
    (9_999, 0.3, 0.291027163192, 0.309089456796),
    (9_999, 0.77777, 0.769490857690, 0.785887053966),
    (9_999, 0.9999, 0.999442924648, 0.999997469022),
    (250_000, 0.123456, 0.122168871041, 0.124751865510),
    (1_000_000, 0.0, 0.000000000000, 0.000003688873),
    (1_000_000, 1e-06, 0.000000025318, 0.000005571631),
    (1_000_000, 2.5e-06, 0.000000415606, 0.000008006360),
    (1_000_000, 0.01, 0.009805906241, 0.010196939814),
    (1_000_000, 0.5, 0.499019519195, 0.500980480805),
    (1_000_000, 0.7654321, 0.764600339437, 0.766262322854),
    (1_000_000, 0.999999, 0.999994428369, 0.999999974682),
];

#[test]
fn small_large_and_fractional_counts_match_a_second_source_to_a_billionth() {
    for (trials, rate, lower, upper) in REFERENCE {
        let found = intervals(1, trials, rate).unwrap().trials;
        assert!(
            (found.lower - lower).abs() < BILLIONTH && (found.upper - upper).abs() < BILLIONTH,
            "{trials} trials at {rate}: {found:?}, expected {lower} to {upper}"
        );
    }
}

#[test]
fn a_width_needs_the_known_number_of_cases() {
    for (width, cases) in [(100.0, 1), (97.5, 1), (50.0, 6), (25.0, 13), (10.0, 36)] {
        assert_eq!(cases_needed(width), Ok(cases), "{width} points");
    }
}

#[test]
fn the_cases_needed_are_enough_and_one_fewer_is_not() {
    for cases in (1..=3_000).chain([9_999, 123_456, 999_999]) {
        let width = width_in_points(cases);
        assert_eq!(cases_needed(width), Ok(cases), "{width} points");
        let narrower = width * (1.0 - BILLIONTH);
        assert_eq!(cases_needed(narrower), Ok(cases + 1), "{narrower} points");
    }
}

/// Cases, trials for each case and a rate: a fixed grid, so a failure repeats.
fn valid_inputs() -> impl Iterator<Item = (u64, u64, f64)> {
    let nearly_one = 1.0 - f64::EPSILON / 2.0;
    let edges = [
        f64::from_bits(1),
        1e-300,
        1e-17,
        1e-9,
        1.0 - 1e-9,
        nearly_one,
    ];
    let rates: Vec<f64> = (0..=100)
        .map(|r| f64::from(r) / 100.0)
        .chain(edges)
        .collect();
    let sizes = (1..=40)
        .flat_map(|cases| [1, 2, 3, 7].map(|trials| (cases, trials)))
        .chain([
            (1_000, 1),
            (1_000, 9),
            (142_857, 7),
            (1, 1_000_000),
            (1_000_000, 1),
        ]);
    sizes.flat_map(move |(cases, trials)| {
        rates
            .clone()
            .into_iter()
            .map(move |rate| (cases, trials, rate))
    })
}

#[test]
fn both_intervals_hold_the_rate_and_stay_between_0_and_1() {
    for (cases, trials, rate) in valid_inputs() {
        let both = intervals(cases, trials, rate).unwrap();
        for found in [both.trials, both.cases] {
            assert!(
                0.0 <= found.lower
                    && found.lower <= rate
                    && rate <= found.upper
                    && found.upper <= 1.0,
                "{cases} cases, {trials} trials each, rate {rate}: {found:?}"
            );
        }
    }
}

#[test]
fn a_rate_and_one_minus_that_rate_mirror_each_other() {
    for (cases, trials, rate) in valid_inputs() {
        let both = intervals(cases, trials, rate).unwrap();
        let mirror = intervals(cases, trials, 1.0 - rate).unwrap();
        for (one, other) in [(both.trials, mirror.trials), (both.cases, mirror.cases)] {
            assert!(
                (one.lower - (1.0 - other.upper)).abs() < BILLIONTH
                    && (one.upper - (1.0 - other.lower)).abs() < BILLIONTH,
                "{cases} cases, {trials} trials each, rate {rate}: {one:?} and {other:?}"
            );
        }
    }
}

#[test]
fn one_trial_for_each_case_makes_the_two_intervals_the_same() {
    for (cases, _, rate) in valid_inputs() {
        let both = intervals(cases, 1, rate).unwrap();
        assert_eq!(both.trials, both.cases, "{cases} cases, rate {rate}");
    }
}

#[test]
fn no_cases_and_no_trials_are_refused_and_one_of_each_is_accepted() {
    assert_eq!(intervals(0, 1, 0.5), Err(StatisticsError::NoCases));
    assert_eq!(intervals(1, 0, 0.5), Err(StatisticsError::NoTrials));
    assert!(intervals(1, 1, 0.5).is_ok());
}

#[test]
fn a_rate_outside_0_to_1_is_refused_and_both_ends_are_accepted() {
    for rate in [
        -f64::from_bits(1),
        1.0 + f64::EPSILON,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ] {
        assert_eq!(
            intervals(5, 4, rate),
            Err(StatisticsError::RateOutOfRange),
            "{rate}"
        );
    }
    assert_eq!(
        intervals(5, 4, f64::NAN),
        Err(StatisticsError::RateNotANumber)
    );
    assert!(intervals(5, 4, 0.0).is_ok());
    assert!(intervals(5, 4, 1.0).is_ok());
}

#[test]
fn a_width_that_is_not_more_than_0_and_at_most_100_is_refused() {
    for width in [0.0, -25.0, 100.0 + 1e-12, f64::INFINITY, f64::NAN] {
        assert_eq!(
            cases_needed(width),
            Err(StatisticsError::WidthOutOfRange),
            "{width}"
        );
    }
    assert!(cases_needed(100.0).is_ok());
}

#[test]
fn a_million_trials_in_total_are_accepted_and_more_are_refused() {
    assert!(intervals(1_000, 1_000, 0.5).is_ok());
    assert!(intervals(1_000_000, 1, 0.5).is_ok());
    for (cases, trials) in [
        (1_000_001, 1),
        (1, 1_000_001),
        (1_001, 1_000),
        (u64::MAX, u64::MAX),
    ] {
        assert_eq!(
            intervals(cases, trials, 0.5),
            Err(StatisticsError::TooManyTrials),
            "{cases} cases, {trials} trials each"
        );
    }
}

#[test]
fn a_width_that_needs_a_million_cases_is_accepted_and_a_narrower_one_is_refused() {
    let width = width_in_points(1_000_000);
    assert_eq!(cases_needed(width), Ok(1_000_000));
    for narrower in [width * (1.0 - BILLIONTH), f64::from_bits(1)] {
        assert_eq!(
            cases_needed(narrower),
            Err(StatisticsError::WidthTooNarrow),
            "{narrower}"
        );
    }
}

#[test]
fn each_refusal_is_one_plain_sentence() {
    let sentences = [
        (StatisticsError::NoCases, "There must be at least 1 case."),
        (
            StatisticsError::NoTrials,
            "There must be at least 1 trial for each case.",
        ),
        (
            StatisticsError::TooManyTrials,
            "There can be at most 1,000,000 trials in total, counting every trial of every case.",
        ),
        (
            StatisticsError::RateNotANumber,
            "The rate must be a number.",
        ),
        (
            StatisticsError::RateOutOfRange,
            "The rate must be from 0 to 1.",
        ),
        (
            StatisticsError::WidthOutOfRange,
            "The width must be more than 0 points and at most 100.",
        ),
        (
            StatisticsError::WidthTooNarrow,
            "A width this narrow needs more than 1,000,000 cases, which is the most that can be worked out.",
        ),
    ];
    for (error, sentence) in sentences {
        assert_eq!(error.to_string(), sentence);
        terms::assert_plain(sentence);
    }
}

#[test]
fn one_interval_is_the_same_as_in_a_pair_and_refuses_the_same() {
    let both = intervals(5, 4, 0.2).unwrap();
    assert_eq!(interval_of(0.2, 20), Ok(both.trials));
    assert_eq!(interval_of(0.2, 5), Ok(both.cases));
    assert!(interval_of(0.2, 1_000_000).is_ok());
    // Their product is one more than the largest number, which would be 0.
    let too_many = Err(StatisticsError::TooManyTrials);
    assert_eq!(intervals(1 << 32, 1 << 32, 0.2), too_many);
    for (rate, total, why) in [
        (0.2, 0, StatisticsError::NoTrials),
        (0.2, 1_000_001, StatisticsError::TooManyTrials),
        (f64::NAN, 5, StatisticsError::RateNotANumber),
        (1.1, 5, StatisticsError::RateOutOfRange),
        (-0.1, 5, StatisticsError::RateOutOfRange),
    ] {
        assert_eq!(interval_of(rate, total), Err(why));
    }
}
