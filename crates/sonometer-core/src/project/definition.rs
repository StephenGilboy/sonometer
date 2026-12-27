//! An eval's definition beside the problems already reported on it. Whoever
//! draws a conclusion from a field reads it here, so that nothing is concluded
//! from a field with a problem.

use super::{Eval, eval};
use crate::catalogue::{Metric, StoppingRule};
use crate::fields::Table;
use crate::finding::{Finding, State};

pub struct Definition<'a> {
    pub eval: &'a Eval,
    table: &'a Table,
    /// The path under the eval of each field with a problem, in the order
    /// they were found.
    problems: Vec<&'a str>,
}

/// The path under the eval of a field that nothing can be concluded from,
/// because it is missing or has a problem.
#[derive(Debug, PartialEq, Eq)]
pub struct Unusable(pub String);

impl<'a> Definition<'a> {
    /// `findings` holds everything found in the definitions.
    pub fn new(eval: &'a Eval, table: &'a Table, findings: &'a [Finding]) -> Definition<'a> {
        let under_eval = |finding: &'a Finding| {
            let field = finding.field.as_deref()?;
            field.strip_prefix(&eval.field)?.strip_prefix('.')
        };
        let problems = findings
            .iter()
            .filter(|finding| finding.file == eval.file && finding.state == State::Problem)
            .filter_map(under_eval)
            .collect();
        Definition {
            eval,
            table,
            problems,
        }
    }

    pub fn has(&self, field: &str) -> bool {
        self.table.contains_key(field)
    }

    /// A field's `value`, which is `None` when it is missing or faulty.
    pub fn read<T>(&self, field: &str, value: Option<T>) -> Result<T, Unusable> {
        let sound = value.filter(|_| !self.problems.contains(&field));
        sound.ok_or_else(|| Unusable(field.to_string()))
    }

    pub fn metric(&self) -> Result<Metric, Unusable> {
        self.read("metric", eval::metric(self.table))
    }

    pub fn stopping_rule(&self) -> Result<StoppingRule, Unusable> {
        self.read("stopping_rule", eval::stopping_rule(self.table))
    }

    /// The most trials that a case may have.
    pub fn most_trials(&self) -> Result<f64, Unusable> {
        let count = |field| self.read(field, eval::count(self.table, field));
        match self.stopping_rule()? {
            StoppingRule::UntilReached => Ok(count("reached_trials")? + count("spare_trials")?),
            StoppingRule::Fixed | StoppingRule::Budget | StoppingRule::FirstSuccess => {
                count("trials_per_case")
            }
        }
    }
}
