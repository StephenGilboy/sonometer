//! The p-value of the sign test.

use sonometer_core::statistics::sign_test;

/// Worked out with SciPy 1.18.1 (`binomtest`), and again with whole numbers in
/// Python.
#[rustfmt::skip]
const REFERENCE: [(u64, u64, f64); 10] = [
    (6, 0, 0.03125),
    (4, 2, 0.6875),
    (5, 1, 0.21875),
    (5, 0, 0.0625),
    (9, 1, 0.021484375),
    (60, 40, 0.05688793364098079),
    (520, 480, 0.21744829320414094),
    (1030, 970, 0.18706188977129684),
    (2600, 2400, 0.004883649737517518),
    (40, 0, 1.8189894035458565e-12),
];

#[test]
fn the_p_value_matches_a_second_source_whichever_way_the_pairs_differ() {
    for (higher, lower, expected) in REFERENCE {
        for found in [sign_test(higher, lower), sign_test(lower, higher)] {
            let is_near = (found - expected).abs() <= expected * 1e-10;
            assert!(is_near, "{higher} and {lower}: {found}, not {expected}");
        }
    }
}

#[test]
fn as_many_each_way_or_none_at_all_gives_1() {
    for pairs in [0, 1, 3, 2000] {
        assert_eq!(sign_test(pairs, pairs), 1.0);
    }
    // Nothing is further from even than one more on one side.
    for fewer in [0, 3, 40_000, 499_999] {
        assert_eq!(sign_test(fewer + 1, fewer), 1.0);
        assert_eq!(sign_test(fewer, fewer + 1), 1.0);
    }
    assert!(sign_test(5, 3) < 1.0);
}

#[test]
fn a_p_value_is_a_chance_for_any_number_of_pairs() {
    for (higher, lower) in [(1_000_000, 0), (500_001, 499_999), (1, 0), (999_999, 1)] {
        let found = sign_test(higher, lower);
        assert!((0.0..=1.0).contains(&found), "{found}");
    }
}
