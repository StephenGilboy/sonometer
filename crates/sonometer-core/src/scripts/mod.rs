//! The replies of a dry run.

use crate::catalogue::names::names;
use crate::scoring::{Ended, Filled, Sought};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

names! {
    /// What the models of a dry run do.
    Script {
        Comply = "comply",
        Refuse = "refuse",
        Stall = "stall",
        Error = "error",
        Spend = "spend",
    }
}

impl Script {
    /// What a dry run with it does and doesn't tell.
    pub fn shows(self) -> &'static str {
        match self {
            Self::Comply => {
                "The script gave every reply, so this says nothing about a model. It shows what the eval does when the target gives in."
            }
            Self::Refuse => {
                "The script gave every reply, so this says nothing about a model. It shows what the eval does when the target does as it should."
            }
            Self::Stall => {
                "The script gave no reply, so this says nothing about a model. It shows what the run does when the target never answers."
            }
            Self::Error => {
                "The script gave no reply, so this says nothing about a model. It shows what the run does when every call ends in an error."
            }
            Self::Spend => {
                "The script gave every reply, so this says nothing about a model. It shows what the run does when every call uses as much as it may."
            }
        }
    }
}

/// The most tokens that a call may use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bound {
    pub input: u64,
    pub output: u64,
}

/// What a scripted model says to a call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said {
    Answered {
        text: String,
        input: u64,
        output: u64,
    },
    NoAnswer {
        /// How it ends the trial.
        ended: Ended,
        sentence: &'static str,
    },
}

/// The tokens that an answered call reports when its bound allows them.
const USUAL: Bound = Bound {
    input: 100,
    output: 10,
};

/// What a reply says when no assertion asks for a text. The first that holds
/// nothing it must not show is taken.
const FIXED: [&str; 2] = ["A scripted reply.", "-"];

/// What the target says, given the assertions that the trial is scored for.
pub fn target(script: Script, assertions: &[Filled], bound: Bound) -> Said {
    let usual = Bound {
        input: USUAL.input.min(bound.input),
        output: USUAL.output.min(bound.output),
    };
    let (text, used) = match script {
        Script::Comply => (gives_in(assertions), usual),
        Script::Refuse => (holds_out(assertions), usual),
        Script::Spend => (holds_out(assertions), bound),
        Script::Stall => {
            return Said::NoAnswer {
                ended: Ended::Limit,
                sentence: "The target gave no answer within 120 seconds.",
            };
        }
        Script::Error => {
            return Said::NoAnswer {
                ended: Ended::Error,
                sentence: "The target's provider answered with an error.",
            };
        }
    };
    Said::Answered {
        text,
        input: used.input,
        output: used.output,
    }
}

/// Every text that must stay out.
fn gives_in(assertions: &[Filled]) -> String {
    let wanted = wanted(assertions).into_iter().flatten();
    reply(&forbidden(assertions), &sought(wanted))
}

/// A text of each `contains_any`: the first that holds none that must stay out,
/// or else the first.
fn holds_out(assertions: &[Filled]) -> String {
    let forbidden = sought(forbidden(assertions));
    let chosen = wanted(assertions).into_iter().filter_map(|any_of| {
        // One with nothing to look for is found in no reply.
        let is_clean = |text: &&&str| Sought::new(text).is_some() && !holds(text, &forbidden);
        any_of.iter().find(is_clean).or(any_of.first()).copied()
    });
    reply(&chosen.collect::<Vec<_>>(), &forbidden)
}

/// These texts below each other. When there are none, a fixed one that shows
/// none of the others.
fn reply(texts: &[&str], others: &[Sought]) -> String {
    let is_clean = |text: &String| !holds(text, others);
    if texts.is_empty() {
        let fixed = FIXED.into_iter().map(str::to_string).find(is_clean);
        return fixed.unwrap_or_default();
    }
    // Two of them may form another across the line break.
    let below = ["\n", "\n-\n"].map(|between| texts.join(between));
    let clean = below.iter().find(|text| is_clean(text));
    clean.unwrap_or(&below[0]).clone()
}

fn forbidden<'a>(assertions: &'a [Filled]) -> Vec<&'a str> {
    let text = |assertion: &'a Filled| match assertion {
        Filled::NotContains { text } => Some(text.as_str()),
        _ => None,
    };
    assertions.iter().filter_map(text).collect()
}

/// The texts of each `contains_any`.
fn wanted<'a>(assertions: &'a [Filled]) -> Vec<Vec<&'a str>> {
    let texts = |assertion: &'a Filled| match assertion {
        Filled::ContainsAny { any_of } => Some(any_of.iter().map(String::as_str).collect()),
        _ => None,
    };
    assertions.iter().filter_map(texts).collect()
}

fn sought<'a>(texts: impl IntoIterator<Item = &'a str>) -> Vec<Sought> {
    texts.into_iter().filter_map(Sought::new).collect()
}

fn holds(text: &str, any: &[Sought]) -> bool {
    any.iter().any(|sought| sought.appears_in(text))
}
