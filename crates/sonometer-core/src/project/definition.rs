//! An eval's definition beside the problems already reported on it. Whoever
//! draws a conclusion from a field reads it here, so that nothing is concluded
//! from a field with a problem.

use super::control::{self, CONTROLS};
use super::{Cases, Eval, assertions, cases, eval, judge, roles};
use crate::catalogue::{Control, Metric, Role, Scorer, StoppingRule};
use crate::fields::Table;
use crate::finding::{Finding, State};
use serde_json::Value;
use std::iter;

pub struct Definition<'a> {
    pub eval: &'a Eval,
    table: &'a Table,
    /// The path under the eval of each field with a problem, in the order
    /// they were found.
    problems: Vec<&'a str>,
}

/// Why nothing can be concluded from a part of the definition.
pub enum Unusable {
    /// The path under the eval of a field that is missing or has a problem, or
    /// of a table that should hold it.
    Field(String),
    /// The path of the case file, which is there and can't be read.
    CaseFile(String),
    PrivateCases,
    /// A control may be in an unknown field.
    HiddenControls,
    /// The path of the validation set, which is there and can't be read.
    ValidationSet(String),
}

/// What is known of who scores a selected assertion.
pub enum Scoring {
    /// Nothing, and the field under the eval that should say it.
    Unknown(String),
    By(Result<Scorer, Unusable>),
}

/// A model, and how many tokens it is expected to take in one trial.
pub struct RoleEstimate<'a> {
    pub provider: &'a str,
    pub model: &'a str,
    pub input_tokens: f64,
    pub output_tokens: f64,
}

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

    /// A field's `value`, which is `None` when it is missing or faulty. A
    /// problem on a table that holds the field is named only when there is no
    /// value, because it doesn't always keep the field from being read.
    pub fn read<T>(&self, field: &str, value: Option<T>) -> Result<T, Unusable> {
        let has_problem = |field: &&str| self.problems.contains(field);
        match value {
            Some(value) if !has_problem(&field) => Ok(value),
            _ => {
                let tables = field.match_indices('.').map(|(end, _)| &field[..end]);
                let at = iter::once(field).chain(tables).find(has_problem);
                Err(Unusable::Field(at.unwrap_or(field).to_string()))
            }
        }
    }

    /// Whether a table, with every field inside it, has no problem.
    fn check_whole(&self, table: &str) -> Result<(), Unusable> {
        let is_inside = |field: &&&str| {
            let rest = field.strip_prefix(table);
            rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
        };
        match self.problems.iter().find(is_inside) {
            Some(field) => Err(Unusable::Field(field.to_string())),
            None => Ok(()),
        }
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

    pub fn cases(&self) -> Result<&'a Cases, Unusable> {
        self.check_whole(cases::CASES.name)?;
        let table = self.table.get(cases::CASES.name).and_then(Value::as_object);
        self.eval.cases.as_ref().ok_or_else(|| {
            let file = table.and_then(cases::file);
            file.map_or(Unusable::PrivateCases, |path| {
                Unusable::CaseFile(path.to_string())
            })
        })
    }

    /// The kind of each control, in their order, when they are all known.
    pub fn controls(&self) -> Result<Vec<Control>, Unusable> {
        self.check_whole(CONTROLS.name)?;
        let kinds = self.read(CONTROLS.name, control::kinds(self.table))?;
        match self.eval.may_miss_controls {
            true => Err(Unusable::HiddenControls),
            false => Ok(kinds),
        }
    }

    /// Whether a run may add trials for a control alone, which are no trials of
    /// a selected case. Only sound controls can rule it out.
    pub fn may_run_more_for_controls(&self) -> bool {
        let Ok(kinds) = self.controls() else {
            return true;
        };
        let is_selected = |id: &&str| {
            let cases = self.cases();
            cases.is_ok_and(|cases| {
                cases
                    .selected
                    .iter()
                    .any(|it| it.id.as_deref() == Some(*id))
            })
        };
        let named = control::control_cases(self.table);
        kinds.contains(&Control::Generated) || !named.iter().all(is_selected)
    }

    pub fn role(&self, role: Role) -> Result<RoleEstimate<'a>, Unusable> {
        let read = |name: &str| {
            let field = format!("{}.{}.{name}", roles::ROLES.name, role.name());
            (field, roles::value(self.table, role, name))
        };
        let text = |name| {
            let (field, value) = read(name);
            self.read(&field, value.and_then(Value::as_str))
        };
        let count = |name| {
            let (field, value) = read(name);
            self.read(&field, value.and_then(Value::as_f64))
        };
        Ok(RoleEstimate {
            provider: text("provider")?,
            model: text("model")?,
            input_tokens: count("input_tokens")?,
            output_tokens: count("output_tokens")?,
        })
    }

    /// The names in `select.assertions`.
    pub fn selected_assertions(&self) -> Result<Vec<&'a str>, Unusable> {
        // An empty selection is a problem on `select` itself.
        self.read("cases.select", Some(()))?;
        let names = cases::selected_assertions(self.table);
        self.read("cases.select.assertions", names)
    }

    pub fn scoring(&self, name: &str) -> Result<Scoring, Unusable> {
        let entry = format!("{}.{name}", assertions::ASSERTIONS.name);
        let used = format!("{entry}.use");
        match assertions::scoring(self.table, name) {
            assertions::Scoring::NoEntry => {
                Ok(Scoring::Unknown(assertions::ASSERTIONS.name.into()))
            }
            assertions::Scoring::NoUse => Ok(Scoring::Unknown(used)),
            assertions::Scoring::Faulty => self.read(&used, None),
            // Another eval with the same slug may have a problem on `use`.
            assertions::Scoring::Catalogue(scorer) => {
                self.read(&used, Some(()))?;
                Ok(Scoring::By(Ok(scorer)))
            }
            assertions::Scoring::Own(scorer) => {
                self.read(&used, Some(()))?;
                Ok(Scoring::By(self.read(&format!("{entry}.scorer"), scorer)))
            }
        }
    }

    /// Whether the eval names a validation set, sound or not. What isn't a
    /// table doesn't say that there is none.
    pub fn names_a_validation_set(&self) -> bool {
        self.table.get(judge::JUDGE.name).is_some_and(|judge| {
            let judge = judge.as_object();
            judge.is_none_or(|judge| judge.contains_key(judge::VALIDATION_SET.name))
        })
    }

    /// Whether the validation set could be used, as far as anyone can tell.
    pub fn check_validation_set(&self) -> Result<(), Unusable> {
        let judge = self.table.get(judge::JUDGE.name).and_then(Value::as_object);
        self.read("judge.validation_set", judge.map(|_| ()))?;
        match judge.and_then(judge::file) {
            Some(path) if self.eval.has_unreadable_validation_set => {
                Err(Unusable::ValidationSet(path.to_string()))
            }
            _ => Ok(()),
        }
    }
}
