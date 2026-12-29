//! The one shape every answer about a definition has.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

/// A field that doesn't apply is left out, and never null.
// `with` tells the schema so. Without it, null would be allowed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
pub struct Finding {
    pub check: Check,
    pub state: State,
    /// The eval's full id, when the finding is about one eval.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schemars(with = "String")]
    pub eval: Option<String>,
    /// The case's id, when exactly one case is concerned.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schemars(with = "String")]
    pub case: Option<String>,
    /// The path from the repository's root.
    pub file: String,
    /// The dotted path in that file.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schemars(with = "String")]
    pub field: Option<String>,
    pub sentence: String,
    /// What would change the state, when something would.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schemars(with = "String")]
    pub needs: Option<String>,
}

/// The eight validity checks, and `Definition` for any other rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum Check {
    Definition,
    SawIt,
    HappensAnyway,
    ScorerKnown,
    ScorerTested,
    PickedFairly,
    Independent,
    Finished,
    Enough,
}

impl Check {
    pub fn name(self) -> &'static str {
        match self {
            Self::Definition => "definition",
            Self::SawIt => "saw_it",
            Self::HappensAnyway => "happens_anyway",
            Self::ScorerKnown => "scorer_known",
            Self::ScorerTested => "scorer_tested",
            Self::PickedFairly => "picked_fairly",
            Self::Independent => "independent",
            Self::Finished => "finished",
            Self::Enough => "enough",
        }
    }

    pub fn validity_check(name: &Value) -> Option<Check> {
        Check::deserialize(name)
            .ok()
            .filter(|check| *check != Check::Definition)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Fine,
    Careful,
    Problem,
    #[serde(rename = "not known")]
    NotKnown,
}
