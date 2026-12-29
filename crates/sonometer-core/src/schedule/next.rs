//! The next thing that a run does.

use super::scores;
use crate::catalogue::Scorer;
use crate::fields::listed;
use crate::prompts::judge_results;
use crate::records::{
    PlayedFor, Recorded, Records, Run, RunAssertion, RunCase, Stopping, Trial, Trials, Why,
};
use crate::scoring::{Ended, Reference};
use std::collections::{BTreeMap, BTreeSet};
use std::slice;

/// What to do. Do it, write its records and ask again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// Ask the judge about an entry, by its number in the run's `validation`.
    Validate { entry: u64 },
    /// Play a trial. The first two are as in its record.
    Play {
        case: String,
        played_for: PlayedFor,
        /// The cases whose assertions it is scored with, and whose texts are to
        /// be looked for.
        scored_for: Vec<String>,
    },
    /// Write a score, with `score`.
    Score {
        trial: u64,
        case: String,
        assertion: String,
        /// Whether `verdict` has to say first what the judge thinks. It has
        /// nothing to say about any other score.
        needs_verdict: bool,
    },
    /// Write this end, or the run has it already.
    End(Why),
}

/// The next step of a run, by its records alone. `stop` is why it has to end
/// now, when it has to: the budget, an interrupt, or a sentence that stops it.
pub fn next(records: &Records, stop: Option<&Why>) -> Step {
    if let Some(end) = &records.end {
        return Step::End(end.why.clone());
    }
    let stopping = match may_start(&records.run) {
        Ok(stopping) => stopping,
        Err(sentence) => return Step::End(Why::Stopped(sentence)),
    };
    let so_far = SoFar::of(records, stopping);
    // One that is due may be the fail that ends a reference case, so those that
    // still wait come last.
    let score = so_far.score(false);
    if let Some(step) = score.or_else(|| so_far.score(stop.is_some())) {
        return step;
    }
    if let Some(why) = stop {
        return Step::End(why.clone());
    }
    so_far
        .entry()
        .or_else(|| so_far.nothing_to_score())
        .or_else(|| so_far.trial())
        .unwrap_or(Step::End(Why::Done))
}

/// Whether the run would go on to another entry or trial if nothing had ended
/// it. Unlike `next`, it passes over the scores that are missing.
pub fn is_cut_short(records: &Records) -> bool {
    let Ok(stopping) = may_start(&records.run) else {
        return false;
    };
    let so_far = SoFar::of(records, stopping);
    so_far.entry().is_some() || (so_far.nothing_to_score().is_none() && so_far.trial().is_some())
}

/// The stopping rule of a run that says all of what it was made from, or why it
/// can't start.
fn may_start(run: &Run) -> Result<Stopping, String> {
    let parts: Vec<&str> = run.digest.not_known().iter().map(|it| it.name()).collect();
    if !parts.is_empty() {
        let parts = listed(&parts);
        return Err(format!(
            "The run can't start, because these parts of what it is made from aren't recorded: {parts}."
        ));
    }
    match run.stopping {
        Recorded::Recorded(stopping) => Ok(stopping),
        Recorded::NotRecorded => {
            Err("The run can't start, because its stopping rule isn't recorded.".into())
        }
    }
}

/// The records, and what is worked out from them once for each step.
struct SoFar<'a> {
    records: &'a Records,
    trials: Trials<'a>,
    /// The assertions for which the judge passed its validation.
    passed: BTreeSet<String>,
    /// What the trials of each reference case gave.
    references: BTreeMap<&'a str, Reference>,
}

impl<'a> SoFar<'a> {
    fn of(records: &'a Records, stopping: Stopping) -> Self {
        let results = judge_results(records).into_iter();
        let passed = results.filter(|it| it.passed).map(|it| it.assertion);
        let references = records.run.cases.iter().filter(|case| case.reference);
        let references = references.map(|case| {
            let figure = scores::reference(records, &case.id);
            (case.id.as_str(), figure)
        });
        Self {
            records,
            trials: Trials::of(records, stopping),
            passed: passed.collect(),
            references: references.collect(),
        }
    }

    /// The first score that is missing. A `cost` waits for the trials of its
    /// reference case, except in a run that has to end.
    fn score(&self, is_stopping: bool) -> Option<Step> {
        let scores = self.records.scores.iter();
        let recorded = scores.map(|it| (it.trial, it.case.as_str(), it.assertion.as_str()));
        let recorded: BTreeSet<_> = recorded.collect();
        let is_ready = |assertion: &RunAssertion| {
            is_stopping || self.reference_of(assertion) != Some(Reference::Waiting)
        };
        self.records.trials.iter().find_map(|trial| {
            let mut due = self.records.due(trial).into_iter();
            due.find_map(|(case, name)| {
                if recorded.contains(&(trial.number, case, name)) {
                    return None;
                }
                let mut assertions = self.records.run.case(case)?.assertions.iter();
                let assertion = assertions.find(|it| it.name == name)?;
                is_ready(assertion).then(|| Step::Score {
                    trial: trial.number,
                    case: case.into(),
                    assertion: name.into(),
                    needs_verdict: self.needs_verdict(trial, case, assertion),
                })
            })
        })
    }

    fn needs_verdict(&self, trial: &Trial, case: &str, assertion: &RunAssertion) -> bool {
        assertion.scorer == Scorer::Judge
            && self.passed.contains(assertion.name.as_str())
            && trial.ended == Ended::Finished
            && !trial.turns.is_empty()
            && scores::shows_nothing(trial, case).is_none()
    }

    fn reference_of(&self, assertion: &RunAssertion) -> Option<Reference> {
        let case = assertion.reference.as_deref()?;
        self.references.get(case).copied()
    }

    /// The first entry that the judge wasn't asked about, whatever it got wrong
    /// before.
    fn entry(&self) -> Option<Step> {
        let asked = &self.records.judge_validations;
        let numbered = (1..).zip(&self.records.run.validation);
        let mut numbers = numbered.map(|(number, _)| number);
        let entry = numbers.find(|number| asked.iter().all(|it| it.entry != *number))?;
        Some(Step::Validate { entry })
    }

    /// The end of a run in which every assertion would be left out of every
    /// trial. One that a person scores can still be scored, from the
    /// transcripts.
    fn nothing_to_score(&self) -> Option<Step> {
        let cases = self.records.run.cases.iter();
        let mut not_passed = Vec::new();
        let mut no_figure = Vec::new();
        for assertion in cases.flat_map(|case| &case.assertions) {
            let name = assertion.name.as_str();
            if assertion.scorer == Scorer::Judge && !self.passed.contains(name) {
                not_passed.push(name);
            } else if self.reference_of(assertion) == Some(Reference::NoFigure) {
                no_figure.extend(assertion.reference.as_deref());
            } else {
                return None;
            }
        }
        let judge = format!(
            "the judge didn't pass its validation for {}",
            listed(&not_passed)
        );
        let reference = format!(
            "no finished trial of these reference cases has recorded tokens: {}",
            listed(&no_figure)
        );
        let why = match (not_passed.is_empty(), no_figure.is_empty()) {
            (true, true) => "no selected case has an assertion".into(),
            (false, true) => judge,
            (true, false) => reference,
            (false, false) => format!("{judge}, and {reference}"),
        };
        let sentence = format!("Nothing is left that could be scored: {why}.");
        Some(Step::End(Why::Stopped(sentence)))
    }

    fn trial(&self) -> Option<Step> {
        self.control_of_a_reference_case()
            .or_else(|| self.reference_case())
            .or_else(|| self.trial_of_a_round())
    }

    /// The controls that cover a reference case. Only a selected one has any.
    /// Each comes after its case, and goes on when that has stopped before it,
    /// as in the rounds.
    fn control_of_a_reference_case(&self) -> Option<Step> {
        let cases = self.records.run.cases.iter();
        let mut cases = cases.filter(|case| case.reference);
        cases.find_map(|case| {
            let own = self.trials.count(PlayedFor::Eval, &case.id);
            let has_stopped = self.trials.is_enough(&case.id);
            let mut controls = self.open_controls(&case.id);
            let control = controls.find(|control| {
                let has_failed =
                    self.trials
                        .has_failed_for(control.played_for, control.case, &case.id);
                control.had < own || (has_stopped && !has_failed)
            });
            control.map(Open::play)
        })
    }

    /// The controls of a case that lack a trial, in the order of the run.
    fn open_controls(&self, covered: &str) -> impl Iterator<Item = Open<'a>> {
        let played = self.records.run.played_controls();
        let its = played.filter(move |(_, _, covers)| covers.iter().any(|it| it == covered));
        its.filter_map(|(position, case, covers)| {
            let played_for = PlayedFor::Control(position);
            let lacks = self.trials.control_lacks(played_for, case, covers);
            (lacks > 0).then(|| Open {
                case,
                played_for,
                scored_for: covers,
                had: self.trials.count(played_for, case),
            })
        })
    }

    /// One reference case after another, so that a run that is cut has one
    /// whole figure and not two halves.
    fn reference_case(&self) -> Option<Step> {
        let mut cases = self.records.run.cases.iter();
        let is_waiting =
            |case: &&RunCase| self.references.get(case.id.as_str()) == Some(&Reference::Waiting);
        let case = cases.find(is_waiting)?;
        Some(match case.selected {
            true => Step::Play {
                case: case.id.clone(),
                played_for: PlayedFor::Eval,
                scored_for: vec![case.id.clone()],
            },
            false => Step::Play {
                case: case.id.clone(),
                played_for: PlayedFor::Reference,
                scored_for: Vec::new(),
            },
        })
    }

    /// The first trial that is left of the earliest round that isn't over. In
    /// each round, every other selected case comes in its order, and after it
    /// its controls. They keep their place there when the case has stopped, so
    /// that a run that is cut has given both sides as many chances.
    fn trial_of_a_round(&self) -> Option<Step> {
        let cases = self.records.run.cases.iter();
        let cases = cases.filter(|case| !case.reference);
        let open = cases.flat_map(|case| {
            let own = (!self.trials.is_enough(&case.id)).then(|| Open {
                case: &case.id,
                played_for: PlayedFor::Eval,
                scored_for: slice::from_ref(&case.id),
                had: self.trials.count(PlayedFor::Eval, &case.id),
            });
            own.into_iter().chain(self.open_controls(&case.id))
        });
        open.min_by_key(|it| it.had).map(Open::play)
    }
}

/// A case that gets another trial for this reason.
struct Open<'a> {
    case: &'a String,
    played_for: PlayedFor,
    scored_for: &'a [String],
    /// The trials that it has had.
    had: u64,
}

impl Open<'_> {
    fn play(self) -> Step {
        Step::Play {
            case: self.case.clone(),
            played_for: self.played_for,
            scored_for: self.scored_for.to_vec(),
        }
    }
}
