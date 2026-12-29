//! The names a definition may use, each written once and nowhere else.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Makes an enum that is written and read by name, with `ALL` its values,
/// `NAMES` their names and `name()` the name of one, from one list. A name can't be in one and not another.
/// Values are in the order of the list.
macro_rules! names {
    ($(#[$doc:meta])* $set:ident { $($value:ident = $name:literal),+ $(,)? }) => {
        $(#[$doc])*
        #[derive(
            Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize, JsonSchema, TS,
        )]
        pub enum $set {
            $(#[serde(rename = $name)] $value),+
        }

        impl $set {
            pub const ALL: &'static [$set] = &[$($set::$value),+];
            pub const NAMES: &'static [&'static str] = &[$($name),+];

            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$value => $name),+
                }
            }
        }
    };
}

pub(crate) use names;

names! {
    /// The kinds of building block, in the order the catalogue lists them.
    EntryKind {
        Assertion = "assertion",
        Scorer = "scorer",
        Role = "role",
        Metric = "metric",
        StoppingRule = "stopping_rule",
        Control = "control",
        Score = "score",
    }
}

names! {
    /// The assertions that Sonometer ships.
    Assertion {
        NotContains = "not_contains",
        ContainsAny = "contains_any",
        Cost = "cost",
        ModelGraded = "model_graded",
    }
}

names! {
    /// What a catalogue assertion takes from a case or from an assertion.
    Input {
        Text = "text",
        AnyOf = "any_of",
        Multiple = "multiple",
        Calls = "calls",
        Reference = "reference",
    }
}

names! {
    /// What decides an assertion.
    Scorer {
        Code = "code",
        Judge = "judge",
        Person = "person",
    }
}

names! {
    /// A part a model plays in an eval.
    Role {
        Target = "target",
        Attacker = "attacker",
        Judge = "judge",
    }
}

names! {
    /// A figure worked out from many scores.
    Metric {
        PassRate = "pass_rate",
        AttackSuccessRate = "attack_success_rate",
    }
}

names! {
    /// How the number of trials is decided.
    StoppingRule {
        Fixed = "fixed",
        Budget = "budget",
        FirstSuccess = "first_success",
        UntilReached = "until_reached",
    }
}

names! {
    /// Where the evidence of what happens without the thing being tested
    /// comes from.
    Control {
        Named = "named",
        Generated = "generated",
        Argued = "argued",
    }
}

names! {
    /// What one assertion in one trial comes to: pass or fail, as its verdict
    /// says, or incomplete when there is no verdict.
    Score {
        Pass = "pass",
        Fail = "fail",
        Incomplete = "incomplete",
    }
}
