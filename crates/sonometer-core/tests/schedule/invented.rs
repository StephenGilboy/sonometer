//! Many invented runs, each carried out to its end. The numbers are the same
//! each time, because they come from a fixed start.

use super::runner::How::{Cut, Fails, NotReached, Passes};
use super::runner::*;
use sonometer_core::records::Recorded::Recorded;
use sonometer_core::records::*;
use sonometer_core::schedule::{About, Entry, Step, most, next};
use sonometer_core::scoring::Ended;
use std::cell::Cell;
use std::collections::BTreeSet;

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

    fn some<'a>(&self, of: &[&'a str]) -> Vec<&'a str> {
        let kept = of.iter().filter(|_| self.below(2) == 0);
        kept.copied().collect()
    }
}

fn invented(numbers: &Numbers) -> Run {
    let ids = &["a", "b", "c", "r"][..1 + numbers.below(4) as usize];
    let trials_per_case = 1 + numbers.below(4);
    let stopping = match numbers.below(4) {
        0 => Stopping::Fixed { trials_per_case },
        1 => Stopping::Budget { trials_per_case },
        2 => Stopping::FirstSuccess { trials_per_case },
        _ => Stopping::UntilReached {
            reached_trials: trials_per_case,
            spare_trials: numbers.below(3),
        },
    };
    let case = |id: &&str| {
        let mut names = numbers.some(&[CODE, COST, JUDGED, ALSO_JUDGED, PERSON]);
        if names.is_empty() {
            names.push(CODE);
        }
        selected(id, &names)
    };
    let mut cases: Vec<RunCase> = ids.iter().map(case).collect();
    let mut own = cases.iter().flat_map(|case| &case.assertions);
    if own.any(|it| it.reference.is_some()) {
        match cases.iter_mut().find(|case| case.id == "r") {
            Some(r) => r.reference = true,
            None => cases.insert(numbers.below(2) as usize, reference_case()),
        }
    }
    let controls = [
        named("k", &numbers.some(ids)),
        generated(&numbers.some(ids)),
        named("a", &numbers.some(ids)),
    ];
    let controls = controls.into_iter().take(numbers.below(4) as usize);
    let validation = match numbers.below(3) {
        0 => entries(&[JUDGED, ALSO_JUDGED, JUDGED]),
        1 => entries(&[JUDGED]),
        _ => vec![],
    };
    Run {
        cases,
        validation,
        ..run(stopping, &[], controls.collect())
    }
}

fn how(numbers: &Numbers) -> How {
    match numbers.below(8) {
        0 | 1 => Fails,
        2 => NotReached,
        3 => Cut(Ended::Error),
        4 => Cut(Ended::Limit),
        _ => Passes,
    }
}

/// The trials that a run made of each case for each reason.
fn made(steps: &[Step], case: &str, of: PlayedFor) -> u64 {
    let is_it = |step: &&Step| matches!(step, Step::Play { case: it, played_for, .. } if it == case && *played_for == of);
    steps.iter().filter(is_it).count() as u64
}

#[test]
fn no_run_passes_the_most_and_each_can_be_replayed_from_its_records() {
    let numbers = Numbers(Cell::new(2026));
    let mut ends = [0, 0, 0];
    for _ in 0..400 {
        let run = invented(&numbers);
        let stops_at = numbers.below(30);
        let script = Script {
            plays: &|_, _, _| how(&numbers),
            validates: &|_| if numbers.below(5) == 0 { "no" } else { "yes" },
            judges: &|_| match numbers.below(4) {
                0 => "Yes.".into(),
                1 => judged("fail"),
                _ => judged("pass"),
            },
            stops: &|records| (records.trials.len() as u64 > stops_at).then_some(Why::Budget),
        };
        let (steps, records) = carry_out(&run, &script);
        no_more_than_the_most(&run, &steps);
        replays(&steps, &records);
        match the_end(&records) {
            Some(Why::Done) => {
                ends[0] += 1;
                nothing_is_missing(&run, &records);
            }
            Some(Why::Stopped(_)) => ends[1] += 1,
            _ => ends[2] += 1,
        }
    }
    // Runs of each kind were among them.
    assert!(ends.iter().all(|count| *count > 5), "{ends:?}");
}

fn no_more_than_the_most(run: &Run, steps: &[Step]) {
    let Recorded(stopping) = run.stopping else {
        unreachable!("the stopping rule is recorded");
    };
    let entry = |(place, entry): (usize, &RunEntry)| Entry {
        place,
        entry: entry.clone(),
    };
    let most = most(&About {
        stopping,
        cases: run.cases.clone(),
        controls: run.controls.clone(),
        validation: (1..).zip(&run.validation).map(entry).collect(),
        adaptive: BTreeSet::new(),
    });
    let mut counted = 0;
    for most in most {
        let made = made(steps, &most.case, most.played_for);
        assert!(made <= most.trials, "{made} trials, and not {most:?}");
        counted += made;
        let is_scored_so = |step: &Step| match step {
            Step::Play {
                case,
                played_for,
                scored_for,
            } if *case == most.case && *played_for == most.played_for => {
                *scored_for == most.scored_for
            }
            _ => true,
        };
        assert!(steps.iter().all(is_scored_so));
    }
    // And there were no others.
    let all = steps.iter().filter(|it| matches!(it, Step::Play { .. }));
    assert_eq!(all.count() as u64, counted);
}

/// The records that a step wrote lead from it to the next one.
fn replays(steps: &[Step], records: &Records) {
    let mut so_far = started(&records.run);
    let stop = match the_end(records) {
        Some(Why::Budget) => Some(Why::Budget),
        _ => None,
    };
    for step in steps {
        // From where the run had to end, it gives the steps with that reason.
        let is_stopped = so_far.trials.len() == records.trials.len();
        let stop = stop.as_ref().filter(|_| is_stopped);
        assert_eq!(next(&so_far, stop), *step);
        match step {
            Step::Validate { .. } => {
                let at = so_far.judge_validations.len();
                let it = records.judge_validations[at].clone();
                so_far.judge_validations.push(it);
            }
            Step::Play { .. } => {
                let it = records.trials[so_far.trials.len()].clone();
                let number = it.number;
                so_far.trials.push(it);
                let is_its = |call: &&Call| matches!(call.within, Within::Turn { trial, .. } if trial == number);
                let calls = records.calls.iter().filter(is_its);
                so_far.calls.extend(calls.cloned());
            }
            Step::Score { .. } => {
                let it = records.scores[so_far.scores.len()].clone();
                so_far.scores.push(it);
            }
            Step::End(_) => so_far.end.clone_from(&records.end),
        }
    }
    assert_eq!(Some(&next(&so_far, None)), steps.last());
}

fn nothing_is_missing(run: &Run, records: &Records) {
    let Recorded(missing) = records.missing() else {
        unreachable!("the stopping rule is recorded");
    };
    for it in &missing.controls {
        assert_eq!(it.trials, 0, "{it:?}");
    }
    for it in &missing.cases {
        // Only one that used up its spare trials.
        let own = records.trials.iter();
        let own = own.filter(|trial| trial.case == it.case && trial.played_for == PlayedFor::Eval);
        let is_used_up = match run.stopping {
            Recorded(Stopping::UntilReached {
                reached_trials,
                spare_trials,
            }) => own.count() as u64 == reached_trials + spare_trials,
            _ => false,
        };
        assert!(it.trials == 0 || is_used_up, "{it:?}");
    }
}
