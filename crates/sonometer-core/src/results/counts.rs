//! What each trial comes to, counted.

use super::rate::{Observed, Row};
use super::{AssertionCounts, CaseCounts, Counts, NotScored};
use crate::catalogue::{Control, Score, Scorer};
use crate::prompts::judge_results;
use crate::records::{
    Missing, PlayedFor, Recorded, Records, RunAssertion, RunCase, RunControl, Trial, TrialStatus,
};
use crate::schedule;
use crate::scoring::{LeftOut, Reference, together};
use std::collections::BTreeMap;

pub(super) struct Outcomes<'a> {
    records: &'a Records,
    /// By trial, case and assertion.
    scores: BTreeMap<(u64, &'a str, &'a str), Score>,
    /// Why an assertion couldn't be scored for a case. One that could isn't in
    /// it. The same holds for every trial, a control's included.
    left_out: BTreeMap<(&'a str, &'a str), LeftOut>,
    missing: Recorded<Missing>,
}

impl<'a> Outcomes<'a> {
    pub fn of(records: &'a Records) -> Self {
        let scores = records.scores.iter();
        let scores = scores.map(|it| ((it.trial, &*it.case, &*it.assertion), it.score));
        Self {
            records,
            scores: scores.collect(),
            left_out: left_out(records),
            missing: records.missing(),
        }
    }

    pub fn of_cases(&self) -> Vec<CaseCounts> {
        let counts = selected(self.records).map(|case| CaseCounts {
            case: case.id.clone(),
            counts: self.own(case, &self.scorable(case)),
        });
        counts.collect()
    }

    pub fn of_assertions(&self) -> Vec<AssertionCounts> {
        let of_one = |assertion: &str| {
            let has_it = |case: &&RunCase| case.assertions.iter().any(|it| it.name == assertion);
            let counts = selected(self.records).filter(has_it).map(|case| {
                let mut names = self.scorable(case);
                names.retain(|name| *name == assertion);
                self.own(case, &names)
            });
            AssertionCounts {
                assertion: assertion.into(),
                counts: counts.fold(Counts::default(), Counts::and),
            }
        };
        self.names().into_iter().map(of_one).collect()
    }

    pub fn left_out(&self) -> Vec<NotScored> {
        let mut not_scored: Vec<NotScored> = Vec::new();
        for assertion in self.names() {
            for case in selected(self.records) {
                let Some(why) = self.left_out.get(&(&*case.id, assertion)) else {
                    continue;
                };
                let mut before = not_scored.iter_mut();
                match before.find(|it| it.assertion == assertion && it.why == *why) {
                    Some(it) => it.cases.push(case.id.clone()),
                    None => not_scored.push(NotScored {
                        assertion: assertion.into(),
                        why: *why,
                        cases: vec![case.id.clone()],
                    }),
                }
            }
        }
        not_scored
    }

    /// Every assertion of the run, once.
    fn names(&self) -> Vec<&'a str> {
        let mut names: Vec<&str> = Vec::new();
        for assertion in selected(self.records).flat_map(|case| &case.assertions) {
            if !names.contains(&&*assertion.name) {
                names.push(&assertion.name);
            }
        }
        names
    }

    /// The assertions of a case that could be scored for it.
    fn scorable(&self, case: &'a RunCase) -> Vec<&'a str> {
        let names = case.assertions.iter().map(|it| it.name.as_str());
        let could_be = |name: &&str| !self.left_out.contains_key(&(&*case.id, *name));
        names.filter(could_be).collect()
    }

    /// The eval's own trials of a case, by these assertions.
    fn own(&self, case: &RunCase, names: &[&str]) -> Counts {
        let is_own = |it: &&Trial| it.played_for == PlayedFor::Eval && it.case == case.id;
        let missing = self.missing(|missing| {
            let mut cases = missing.cases.iter();
            cases.find(|it| it.case == case.id).map(|it| it.trials)
        });
        let trials = self.records.trials.iter().filter(is_own);
        self.counts(&case.id, names, trials, missing)
    }

    /// The trials of each control, once for each case that it covers. An argued
    /// one is never played.
    pub fn of_controls(&self) -> Vec<Row<'a>> {
        let controls = (1..).zip(&self.records.run.controls);
        let of_one = |(position, control): (u64, &'a RunControl)| {
            let played = control.played().into_iter();
            let rows = played.flat_map(move |(played, covers)| {
                let covered = selected(self.records).filter(|case| covers.contains(&case.id));
                covered.map(move |case| Row {
                    case: &case.id,
                    observed: match control.kind {
                        Control::Named => Observed::Named(played),
                        Control::Generated | Control::Argued => Observed::Own(played),
                    },
                    counts: self.of_control(position, played, case),
                })
            });
            rows.collect::<Vec<_>>()
        };
        controls.flat_map(of_one).collect()
    }

    fn of_control(&self, position: u64, played: &str, covered: &'a RunCase) -> Counts {
        let its = PlayedFor::Control(position);
        let is_its = |it: &&Trial| it.played_for == its && it.case == played;
        let missing = self.missing(|missing| {
            let mut controls = missing.controls.iter();
            let it = controls.find(|it| it.control == position && it.case == played);
            it.map(|it| it.trials)
        });
        let trials = self.records.trials.iter().filter(is_its);
        self.counts(&covered.id, &self.scorable(covered), trials, missing)
    }

    /// What a trial comes to for each case that it is scored for. Nothing when no
    /// assertion of that case can be scored.
    pub fn of_trial(&self, trial: &'a Trial) -> Vec<Option<Score>> {
        let cases = self.records.run.scored_for(trial).unwrap_or_default();
        let cases = cases.into_iter().filter_map(|id| self.records.run.case(id));
        let of_case = |case: &'a RunCase| self.outcome(trial, &case.id, &self.scorable(case));
        cases.map(of_case).collect()
    }

    fn outcome(&self, trial: &Trial, case: &str, names: &[&str]) -> Option<Score> {
        // A score that is missing belongs to a run that was cut off.
        let score = |name: &&str| {
            let score = self.scores.get(&(trial.number, case, *name));
            score.copied().unwrap_or(Score::Incomplete)
        };
        together(names.iter().map(score))
    }

    fn missing(&self, of: impl Fn(&Missing) -> Option<u64>) -> Recorded<u64> {
        match &self.missing {
            Recorded::Recorded(missing) => Recorded::Recorded(of(missing).unwrap_or_default()),
            Recorded::NotRecorded => Recorded::NotRecorded,
        }
    }

    fn counts(
        &self,
        case: &str,
        names: &[&str],
        trials: impl Iterator<Item = &'a Trial>,
        missing: Recorded<u64>,
    ) -> Counts {
        let mut counts = Counts::default();
        for trial in trials {
            let count = match self.outcome(trial, case, names) {
                _ if trial.status == TrialStatus::SetAside => &mut counts.set_aside,
                Some(Score::Pass) => &mut counts.passed,
                Some(Score::Fail) => &mut counts.failed,
                Some(Score::Incomplete) => &mut counts.incomplete,
                None => &mut counts.no_outcome,
            };
            *count += 1;
        }
        if let Recorded::Recorded(missing) = missing {
            let count = match names.is_empty() {
                true => &mut counts.no_outcome,
                false => &mut counts.incomplete,
            };
            *count = count.saturating_add(missing);
        }
        Counts { missing, ..counts }
    }
}

impl Default for Counts {
    fn default() -> Self {
        Self {
            passed: 0,
            failed: 0,
            incomplete: 0,
            set_aside: 0,
            no_outcome: 0,
            missing: Recorded::Recorded(0),
        }
    }
}

impl Counts {
    /// Both together. A stopping rule may ask for more trials than can be
    /// counted.
    pub(super) fn and(self, other: Self) -> Self {
        Self {
            passed: self.passed.saturating_add(other.passed),
            failed: self.failed.saturating_add(other.failed),
            incomplete: self.incomplete.saturating_add(other.incomplete),
            set_aside: self.set_aside.saturating_add(other.set_aside),
            no_outcome: self.no_outcome.saturating_add(other.no_outcome),
            missing: match (self.missing, other.missing) {
                (Recorded::Recorded(one), Recorded::Recorded(other)) => {
                    Recorded::Recorded(one.saturating_add(other))
                }
                _ => Recorded::NotRecorded,
            },
        }
    }
}

fn selected(records: &Records) -> impl Iterator<Item = &RunCase> {
    records.run.cases.iter().filter(|case| case.selected)
}

/// The recorded scores say what was left out. Only where a case has none of an
/// assertion is it worked out, as it would have been for a trial.
fn left_out(records: &Records) -> BTreeMap<(&str, &str), LeftOut> {
    let mut said: BTreeMap<(&str, &str), Option<LeftOut>> = BTreeMap::new();
    for score in &records.scores {
        let why = said.entry((&score.case, &score.assertion)).or_default();
        *why = why.or(score.left_out);
    }
    let missed: Vec<(String, bool)> = judge_results(records)
        .into_iter()
        .map(|it| (it.assertion, it.right < it.asked))
        .collect();
    let mut left_out = BTreeMap::new();
    for case in selected(records) {
        for assertion in &case.assertions {
            let key = (&*case.id, &*assertion.name);
            let why = match said.get(&key) {
                Some(why) => *why,
                None => would_be(records, assertion, &missed),
            };
            left_out.extend(why.map(|why| (key, why)));
        }
    }
    left_out
}

/// A judge that wasn't asked about every entry yet and missed none, and a
/// reference case whose trials haven't all ended, leave nothing out.
fn would_be(
    records: &Records,
    assertion: &RunAssertion,
    missed: &[(String, bool)],
) -> Option<LeftOut> {
    let judge = || missed.iter().find(|(name, _)| *name == assertion.name);
    match (assertion.scorer, &assertion.reference) {
        (Scorer::Person, _) => Some(LeftOut::PersonScores),
        (Scorer::Judge, _) if judge().is_none_or(|(_, has_missed)| *has_missed) => {
            Some(LeftOut::JudgeNotValidated)
        }
        (_, Some(case)) if schedule::reference(records, case) == Reference::NoFigure => {
            Some(LeftOut::NoReferenceFigure)
        }
        _ => None,
    }
}
