//! The models and parameters that an eval's definition names.

use super::eval::PARAMETERS;
use super::roles::{self, ROLES};
use crate::catalogue::Role;
use crate::fields::Table;
use crate::records::{Configuration, Model};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Configured {
    pub roles: BTreeMap<Role, Model>,
    pub parameters: BTreeMap<String, String>,
}

/// `None` when one of them can't be told.
pub fn configured(eval: &Table) -> Option<Configured> {
    let named = eval.get(ROLES.name)?.as_object()?;
    let is_named = |role: &&Role| named.contains_key(role.name());
    let text = |role, name| Some(roles::value(eval, role, name)?.as_str()?.to_string());
    let model = |role: &Role| {
        let model = Model {
            provider: text(*role, "provider")?,
            model: text(*role, "model")?,
        };
        Some((*role, model))
    };
    let parameters = match eval.get(PARAMETERS.name) {
        None => BTreeMap::new(),
        Some(parameters) => {
            let one =
                |(name, value): (&String, &Value)| Some((name.clone(), value.as_str()?.into()));
            parameters
                .as_object()?
                .iter()
                .map(one)
                .collect::<Option<_>>()?
        }
    };
    Some(Configured {
        roles: Role::ALL
            .iter()
            .filter(is_named)
            .map(model)
            .collect::<Option<_>>()?,
        parameters,
    })
}

impl Configured {
    /// Whether a run was made with these. It goes over the roles of the run,
    /// because a definition may name one that no case needs.
    pub fn is_of(&self, run: &Configuration) -> bool {
        self.roles_that_differ(run).is_empty() && self.parameters == run.parameters
    }

    /// The roles of a run for which the definition doesn't name the same model of
    /// the same provider. The target is one of them when the run has none.
    pub fn roles_that_differ(&self, run: &Configuration) -> Vec<Role> {
        let is_other = |role: &&Role| match run.roles.get(*role) {
            Some(model) => self.roles.get(*role) != Some(model),
            None => **role == Role::Target,
        };
        Role::ALL.iter().filter(is_other).copied().collect()
    }

    /// The names of the parameters that a run had with another value, or that
    /// only one of the two has.
    pub fn parameters_that_differ(&self, run: &Configuration) -> Vec<String> {
        let names = self.parameters.keys().chain(run.parameters.keys());
        let mut names: Vec<&String> = names
            .filter(|name| self.parameters.get(*name) != run.parameters.get(*name))
            .collect();
        names.sort();
        names.dedup();
        names.into_iter().cloned().collect()
    }
}
