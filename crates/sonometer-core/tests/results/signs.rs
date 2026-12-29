//! The sign test over the pairs of a run.

use super::invented::Came::{F, I, P};
use super::invented::*;
use sonometer_core::catalogue::Metric;
use sonometer_core::records::{PlayedFor, Run, Stopping};
use sonometer_core::results::{SignTest, Told};
use sonometer_core::statistics::sign_test;

/// What the trials of a case came to, and those of its control.
type Pair<'a> = (&'a [Came], &'a [Came]);

/// A run of these pairs, with nothing more to come.
fn played(run: Run, pairs: &[Pair]) -> Written {
    let ids: Vec<String> = ('a'..).take(pairs.len()).map(|id| id.to_string()).collect();
    let covers: Vec<&str> = ids.iter().map(|id| &**id).collect();
    let run = Run {
        controls: vec![generated(&covers)],
        ..run
    };
    let both = covers.iter().zip(pairs);
    both.fold(Written::new(&run), |it, (id, (own, control))| {
        it.trials(id, own).controls(id, control)
    })
}

fn sign(written: Written) -> SignTest {
    let figures = of(&written.cut_off());
    let comparison = figures.comparison.unwrap_or_else(|| unreachable!());
    comparison.sign_test.unwrap_or_else(|| unreachable!())
}

fn told(run: Run, pairs: &[Pair]) -> Told {
    match sign(played(run, pairs)) {
        SignTest::Told(told) => told,
        other => unreachable!("{other:?}"),
    }
}

const WORSE: Pair = (&[F, P], &[P, P]);
const BETTER: Pair = (&[P, P], &[F, P]);
const SAME: Pair = (&[F, P], &[P, F]);

#[test]
fn six_cases_that_differ_one_way_have_a_p_value_of_0_03125() {
    let six = |pairs: &[Pair]| {
        let told = told(plain(fixed(2), pairs.len()), pairs);
        assert_eq!((told.pairs, told.no_pair, told.uneven_pairs), (6, 0, 0));
        assert_eq!(told.p_value, sign_test(told.higher, told.lower));
        (told.higher, told.lower, (told.p_value * 1e5).round() / 1e5)
    };
    assert_eq!(six(&[WORSE; 6]), (6, 0, 0.03125));
    assert_eq!(six(&[BETTER; 6]), (0, 6, 0.03125));
    let mut five = [WORSE; 6];
    five[3] = BETTER;
    assert_eq!(six(&five), (5, 1, 0.21875));
    five[3] = SAME;
    assert_eq!(six(&five), (5, 0, 0.0625));
    assert_eq!(six(&[SAME; 6]), (0, 0, 1.0));
}

#[test]
fn a_pass_rate_shows_its_effect_by_what_passed() {
    let run = Run {
        metric: Metric::PassRate,
        ..plain(fixed(2), 6)
    };
    let told = told(run, &[WORSE; 6]);
    assert_eq!((told.higher, told.lower), (0, 6));
}

#[test]
fn five_pairs_give_a_text_and_no_number() {
    let sign = sign(played(plain(fixed(2), 5), &[WORSE; 5]));
    assert_eq!(sign, SignTest::TooFew);
    let json = serde_json::to_value(sign).unwrap();
    assert_eq!(json, "too few cases to tell");
}

#[test]
fn a_case_with_nothing_scored_on_one_side_is_no_pair() {
    let cut: Pair = (&[I, I], &[P, P]);
    let mut pairs = vec![WORSE; 6];
    pairs.extend([cut, (&[F, F], &[I, I])]);
    let told = told(plain(fixed(2), 8), &pairs);
    assert_eq!((told.pairs, told.no_pair), (6, 2));
    assert_eq!((told.higher, told.lower), (6, 0));
    // It doesn't make up the number of pairs either.
    let sign = sign(played(
        plain(fixed(2), 6),
        &[WORSE, WORSE, WORSE, WORSE, WORSE, cut],
    ));
    assert_eq!(sign, SignTest::TooFew);
}

#[test]
fn rates_over_different_numbers_of_trials_are_compared_exactly() {
    let third: Pair = (&[F, P, P], &[F, F, P, P, P, P]);
    let pairs = [
        third,
        (&[F, P, P, P], &[F, P, P]),
        (&[P, F, P, I], &[P, P, F]),
        (&[P, P, P], &[P, P, P]),
        (&[P, P, P], &[P, P, P]),
        (&[F, P], &[F, F, P, P, P]),
    ];
    let told = told(plain(fixed(6), 6), &pairs);
    // 1 of 3 is 2 of 6. 1 of 4 is less than 1 of 3. 1 of 2 is more than 2 of 5.
    assert_eq!((told.higher, told.lower), (1, 1));
    // The third pair has 3 scored trials on each side.
    assert_eq!((told.pairs, told.uneven_pairs), (6, 3));
}

#[test]
fn two_controls_generated_from_one_case_are_one_side_of_its_pair() {
    // `check` finds a problem in this, and a run's records may still have it.
    let ids = ["a", "b", "c", "d", "e", "f"];
    let run = Run {
        controls: vec![generated(&ids), generated(&["a"])],
        ..plain(fixed(2), 6)
    };
    let written = ids.iter().fold(Written::new(&run), |it, id| {
        it.trials(id, &[F, P]).controls(id, &[F, F])
    });
    let second = |it: Written| it.play("a", PlayedFor::Control(2), true, &[("a", &[P])]);
    let SignTest::Told(told) = sign(second(second(written))) else {
        unreachable!("there are six pairs")
    };
    // 2 of 4 for `a`, and 2 of 2 for the others.
    assert_eq!((told.pairs, told.higher, told.lower), (6, 0, 5));
}

#[test]
fn only_the_cases_with_a_control_of_their_own_are_pairs() {
    let ids = ["a", "b", "c", "d", "e", "f"];
    let run = Run {
        controls: vec![generated(&ids), named("k", &["g"])],
        ..plain(fixed(1), 7)
    };
    let mut written = ids.iter().fold(Written::new(&run), |it, id| {
        it.trials(id, &[F]).controls(id, &[P])
    });
    written = written.trials("g", &[P]);
    written = written.play("k", PlayedFor::Control(2), true, &[("g", &[F])]);
    let SignTest::Told(told) = sign(written) else {
        unreachable!("there are six pairs")
    };
    assert_eq!((told.pairs, told.no_pair), (6, 0));
    assert_eq!((told.higher, told.lower), (6, 0));
}

#[test]
fn under_first_success_a_pair_is_two_complete_cases() {
    let pairs: [Pair; 9] = [
        // Both failed, however late.
        (&[F], &[P, P, F]),
        (&[F], &[P, P, P]),
        (&[P, P, F], &[P, P, P]),
        (&[P, P, P], &[F]),
        (&[P, P, P], &[P, P, P]),
        (&[P, P, F], &[F]),
        // Nobody knows yet how these would have ended.
        (&[F], &[P, P]),
        (&[P, I, P], &[F]),
        (&[P, P, P], &[I, I, I]),
    ];
    let told = told(plain(first_success(3), 9), &pairs);
    assert_eq!((told.pairs, told.no_pair, told.uneven_pairs), (6, 3, 0));
    assert_eq!((told.higher, told.lower), (2, 1));
}

/// Every way that the trials of one side can go, with its chance when each trial
/// fails with chance 0.3.
fn ways(stopping: Stopping) -> Vec<(Vec<Came>, f64)> {
    let mut ways = vec![(vec![], 1.0)];
    for _ in 0..3 {
        ways = ways
            .into_iter()
            .flat_map(|(came, chance): (Vec<Came>, f64)| {
                let is_over = matches!(stopping, Stopping::FirstSuccess { .. });
                if is_over && came.contains(&F) {
                    return vec![(came, chance)];
                }
                let with = |one| came.iter().copied().chain([one]).collect();
                vec![(with(F), chance * 0.3), (with(P), chance * 0.7)]
            })
            .collect();
    }
    ways
}

#[test]
fn two_sides_that_behave_the_same_differ_as_often_either_way() {
    for stopping in [fixed(3), first_success(3)] {
        let mut higher = 0.0;
        let mut lower = 0.0;
        for (own, own_chance) in ways(stopping) {
            for (control, control_chance) in ways(stopping) {
                let same: Pair = (&[P, P, P], &[P, P, P]);
                let pairs = [(&own[..], &control[..]), same, same, same, same, same];
                let told = told(plain(stopping, 6), &pairs);
                assert_eq!((told.pairs, told.uneven_pairs), (6, 0));
                higher += own_chance * control_chance * told.higher as f64;
                lower += own_chance * control_chance * told.lower as f64;
            }
        }
        assert!(higher > 0.1 && is_near(higher, lower), "{higher}, {lower}");
    }
}
