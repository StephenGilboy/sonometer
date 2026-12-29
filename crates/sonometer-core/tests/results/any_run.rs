//! Many invented runs, each counted a second time from how it was made. The
//! numbers are the same each time, because they come from a fixed start.

use super::invented::Came::{F, I, Lost, P};
use super::invented::*;
use sonometer_core::records::{Stopping, Why};
use sonometer_core::results::{Counts, Found};
use std::cell::Cell;

/// Numbers that look like chance (the SplitMix64 sequence).
struct Numbers(Cell<u64>);

impl Numbers {
    fn below(&self, limit: u64) -> u64 {
        self.0.set(self.0.get().wrapping_add(0x9e37_79b9_7f4a_7c15));
        let mut it = self.0.get();
        it = (it ^ (it >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        it = (it ^ (it >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (it ^ (it >> 31)) % limit
    }
}

fn all(counts: &Counts) -> u64 {
    counts.passed + counts.failed + counts.incomplete + counts.set_aside + counts.no_outcome
}

fn sum(of: impl Iterator<Item = [u64; 5]>) -> [u64; 5] {
    of.fold([0; 5], |sum, it| std::array::from_fn(|at| sum[at] + it[at]))
}

fn five(counts: &Counts) -> [u64; 5] {
    let it = counts;
    [
        it.passed,
        it.failed,
        it.incomplete,
        it.set_aside,
        it.no_outcome,
    ]
}

#[test]
fn the_counts_of_any_run_add_up() {
    let numbers = Numbers(Cell::new(2026));
    let mut with_a_rate = 0;
    for _ in 0..300 {
        let trials = 1 + numbers.below(4);
        let stopping = match numbers.below(4) {
            0 => fixed(trials),
            1 => first_success(trials),
            2 => Stopping::Budget {
                trials_per_case: trials,
            },
            _ => Stopping::UntilReached {
                reached_trials: trials,
                spare_trials: 2,
            },
        };
        let is_until_reached = matches!(stopping, Stopping::UntilReached { .. });
        let sets: [&[&str]; 5] = [
            &[CODE],
            &[CODE, JUDGED],
            &[PERSON, CODE],
            &[PERSON],
            &[JUDGED],
        ];
        let ids = &["a", "b", "c", "d"][..1 + numbers.below(4) as usize];
        let sets: Vec<&[&str]> = ids
            .iter()
            .map(|_| sets[numbers.below(5) as usize])
            .collect();
        let cases = ids.iter().zip(&sets).map(|(id, names)| case(id, names));
        let is_cut = numbers.below(2) == 0;
        let mut written = Written::new(&run(stopping, cases.collect()));
        // For each case, what its trials come to.
        let mut expected = vec![[0; 5]; ids.len()];
        for ((id, names), expected) in ids.iter().zip(&sets).zip(&mut expected) {
            for _ in 0..numbers.below(trials + 1) {
                if is_until_reached && numbers.below(3) == 0 {
                    written = written.set_aside(id);
                    expected[3] += 1;
                    continue;
                }
                let came = |name: &&str| match (*name, numbers.below(6)) {
                    (PERSON, _) => Came::Out,
                    (_, 0) => F,
                    (_, 1) => I,
                    (_, 2) if is_cut => Lost,
                    _ => P,
                };
                let came: Vec<Came> = names.iter().map(came).collect();
                written = written.trial(id, &came);
                let has = |one: Came| came.contains(&one);
                let at = match came[..] {
                    [Came::Out] => 4,
                    _ if has(F) => 1,
                    _ if has(I) || has(Lost) => 2,
                    _ => 0,
                };
                expected[at] += 1;
            }
        }
        // Where a judged assertion has no score, it is left out, because the judge
        // has no entry.
        let has_judged = sets.iter().any(|names| names.contains(&JUDGED));
        let records = match is_cut {
            true => written.cut_off(),
            false => written.ended(Why::Interrupted),
        };
        let figures = of(&records);
        for (at, expected) in expected.iter().enumerate() {
            let counts = &figures.cases[at].counts;
            let sonometer_core::records::Recorded::Recorded(missing) = counts.missing else {
                unreachable!("the rule is recorded")
            };
            assert_eq!(all(counts), expected.iter().sum::<u64>() + missing);
            if !has_judged {
                let mut expected = *expected;
                expected[if sets[at] == [PERSON] { 4 } else { 2 }] += missing;
                assert_eq!(five(counts), expected);
            }
        }
        let cases = figures.cases.iter().map(|it| five(&it.counts));
        assert_eq!(five(&figures.eval.counts), sum(cases));
        for assertion in &figures.assertions {
            let has_it = |at: &usize| sets[*at].contains(&&*assertion.assertion);
            let trials = (0..ids.len()).filter(has_it);
            let trials = trials.map(|at| all(&figures.cases[at].counts));
            assert_eq!(all(&assertion.counts), trials.sum::<u64>());
        }
        if let Found::Rate(rate) = &figures.eval.found {
            with_a_rate += 1;
            let interval = rate.trials_interval.unwrap_or(rate.cases_interval);
            assert!(interval.lower <= rate.rate && rate.rate <= interval.upper);
            assert!(rate.counted <= rate.out_of);
        }
    }
    assert!(with_a_rate > 100, "{with_a_rate}");
}
