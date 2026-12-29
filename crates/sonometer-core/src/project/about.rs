//! What a run of an eval is about, before it starts.

use super::assertions::{self, Scoring};
use super::case_file::{self, CaseFile};
use super::control::{self, CONTROLS};
use super::fit::{self, Coverage};
use super::{Known, eval, inputs, validation_set};
use crate::cases::{Case, Goal};
use crate::catalogue::{Control, Scorer, StoppingRule};
use crate::fields::{Table, items};
use crate::records::{RunAssertion, RunCase, RunControl, RunEntry, Stopping};
use std::collections::{BTreeMap, BTreeSet};

/// What the definition says of a run. The run's first record holds it too.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct About {
    pub stopping: Stopping,
    pub cases: Vec<RunCase>,
    pub controls: Vec<RunControl>,
    pub validation: Vec<Entry>,
    /// What the attacker wants in each case that has one, by the case's id and
    /// among all that are played.
    pub adaptive: BTreeMap<String, Goal>,
}

/// An entry that the judge is asked about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Its place in the validation set, from 1. The entries that no judge is
    /// asked about are left out here, and a run counts only the others.
    pub place: usize,
    pub entry: RunEntry,
}

/// `None` when any part of it can't be read. Other problems it doesn't see, such
/// as a control under a misspelt name.
pub fn about(eval: &Table, known: &Known) -> Option<About> {
    let file = case_file::of(eval, known)?;
    let selected = file.selected();
    let mut references = BTreeSet::new();
    let mut assertions = Vec::new();
    for case in &selected {
        let names = file.selection.scored_on(case).into_iter();
        let of_case = names.map(|name| assertion(eval, &file, case, name));
        let of_case: Vec<RunAssertion> = of_case.collect::<Option<_>>()?;
        references.extend(of_case.iter().filter_map(|it| it.reference.clone()));
        assertions.push((case.own_id()?, of_case));
    }
    let played = fit::played(eval, &file);
    let adaptive = played.iter().filter(|case| file.shape.is_adaptive(case));
    let goal = |case: &&Case| {
        let goal = Goal::of(case.value(file.shape.adaptive?)?)?;
        Some((case.own_id()?.to_string(), goal))
    };
    let run_case = |case: &&Case| {
        let id = case.own_id()?;
        let own = assertions.iter().find(|(selected, _)| *selected == id);
        let is_reference = references.contains(id);
        (own.is_some() || is_reference).then(|| RunCase {
            id: id.into(),
            selected: own.is_some(),
            reference: is_reference,
            assertions: own.map(|(_, own)| own.clone()).unwrap_or_default(),
        })
    };
    Some(About {
        stopping: stopping(eval)?,
        cases: played.iter().filter_map(run_case).collect(),
        controls: controls(eval, &file, &selected)?,
        validation: validation_set::entries(eval, known)?,
        adaptive: adaptive.map(goal).collect::<Option<_>>()?,
    })
}

fn stopping(eval: &Table) -> Option<Stopping> {
    /// Above it, not every whole number can be told from the next.
    const MOST: f64 = 9_007_199_254_740_992.0;
    let count = |field| {
        let count = eval::count(eval, field).filter(|count| *count <= MOST)?;
        Some(count as u64)
    };
    let trials_per_case = || count("trials_per_case");
    Some(match eval::stopping_rule(eval)? {
        StoppingRule::Fixed => Stopping::Fixed {
            trials_per_case: trials_per_case()?,
        },
        StoppingRule::Budget => Stopping::Budget {
            trials_per_case: trials_per_case()?,
        },
        StoppingRule::FirstSuccess => Stopping::FirstSuccess {
            trials_per_case: trials_per_case()?,
        },
        StoppingRule::UntilReached => Stopping::UntilReached {
            reached_trials: count("reached_trials")?,
            spare_trials: count("spare_trials")?,
        },
    })
}

fn assertion(eval: &Table, file: &CaseFile, case: &Case, name: &str) -> Option<RunAssertion> {
    let scorer: Scorer = match assertions::scoring(eval, name) {
        Scoring::Catalogue(scorer) | Scoring::Own(Some(scorer)) => scorer,
        Scoring::NoEntry | Scoring::NoUse | Scoring::Faulty | Scoring::Own(None) => return None,
    };
    let reference = match assertions::takes_a_reference(eval, name) {
        true => Some(inputs::reference_case(eval, file, name, case)?.to_string()),
        false => None,
    };
    Some(RunAssertion {
        name: name.into(),
        scorer,
        reference,
    })
}

fn controls(eval: &Table, file: &CaseFile, selected: &[&Case]) -> Option<Vec<RunControl>> {
    let coverage = Coverage::of(eval);
    let kinds = control::kinds(eval)?;
    let controls = items(eval, CONTROLS.name)?;
    let of_one = |(position, (kind, control)): (usize, (Control, &Table))| {
        control::covers(control)?;
        let covered = selected
            .iter()
            .filter(|case| coverage.controls(file, case).contains(&position));
        let case = match kind {
            Control::Named => Some(control::control_case(control).filter(|id| file.has_one(id))?),
            Control::Generated | Control::Argued => None,
        };
        Some(RunControl {
            kind,
            case: case.map(str::to_string),
            covers: covered
                .filter_map(|case| Some(case.own_id()?.to_string()))
                .collect(),
            made: BTreeMap::new(),
        })
    };
    let numbered = (1..).zip(kinds.into_iter().zip(controls));
    numbered.map(of_one).collect()
}
