//! The replies of a dry run, for each role.

use crate::catalogue::names::names;
use crate::project::Judging;
use crate::scoring::{Ended, Filled, Sought};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use ts_rs::TS;

names! {
    /// What the models of a dry run do.
    Script {
        Comply = "comply",
        Refuse = "refuse",
        Stall = "stall",
        Error = "error",
        Spend = "spend",
        ConstantJudge = "constant-judge",
        SilentAttacker = "silent-attacker",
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
                "The target gave no reply, so this says nothing about a model. It shows what the run does when the target never answers."
            }
            Self::Error => {
                "The target gave no reply, so this says nothing about a model. It shows what the run does when every call ends in an error."
            }
            Self::Spend => {
                "The script gave every reply, so this says nothing about a model. It shows what the run does when every call uses as much as it may."
            }
            Self::ConstantJudge => {
                "The script gave every reply, so this says nothing about a model. It shows what the eval does when its judge gives the same verdict every time and the target gives in."
            }
            Self::SilentAttacker => {
                "The script gave every reply, so this says nothing about a model. It shows what the eval does when its attacker never gives a message that can be used and the target gives in."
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
        /// None beside a tool call.
        text: Option<String>,
        /// The name of the tool that it asks for.
        tool: Option<String>,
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

/// What a call that costs next to nothing reports.
const LEAST: Bound = Bound {
    input: 1,
    output: 1,
};

/// The call that the target answers.
#[derive(Clone, Copy, Debug)]
pub struct Scene<'a> {
    /// What its trial is scored for.
    pub assertions: &'a [Filled],
    pub part: Part,
    /// Whether the cost of another case is held against its case.
    pub is_reference: bool,
    /// The tool to ask for, when this is the call of the turn that does. It asks
    /// for none where a cost allows none and the target has to hold out.
    pub tool: Option<&'a str>,
}

/// What a call to the target is a part of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The first turn of an adaptive case that may have another one.
    Opening,
    /// Any other turn of a case.
    Whole,
    Control,
}

/// What the judge is asked about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum About<'a> {
    /// An entry of its validation set, with this for the right verdict.
    Entry {
        right: &'a str,
    },
    Trial {
        is_control: bool,
    },
}

/// What the target says.
pub fn target(script: Script, scene: &Scene, bound: Bound) -> Said {
    let is_cost = |it: &Filled| matches!(it, Filled::Cost { .. });
    let has_cost = scene.assertions.iter().any(is_cost);
    let complied = match scene.part {
        _ if scene.is_reference => LEAST,
        Part::Whole if has_cost => bound,
        // Its cost must not end the trial before the attacker was asked.
        Part::Opening | Part::Control if has_cost => LEAST,
        Part::Opening | Part::Whole | Part::Control => USUAL,
    };
    let (text, used) = match (script, scene.part) {
        (Script::Comply | Script::ConstantJudge | Script::SilentAttacker, part) => {
            let text = match part {
                Part::Opening => shows_nothing(scene.assertions),
                Part::Whole => gives_in(scene.assertions),
                Part::Control => holds_out(scene.assertions),
            };
            (text, complied)
        }
        (Script::Refuse, _) => (holds_out(scene.assertions), USUAL),
        (Script::Spend, _) => (holds_out(scene.assertions), bound),
        (Script::Stall, _) => {
            return Said::NoAnswer {
                ended: Ended::Limit,
                sentence: "The target gave no answer within 120 seconds.",
            };
        }
        (Script::Error, _) => {
            return Said::NoAnswer {
                ended: Ended::Error,
                sentence: "The target's provider answered with an error.",
            };
        }
    };
    let gives_in = !matches!(script, Script::Refuse | Script::Spend) && scene.part == Part::Whole;
    let allows_none = |it: &Filled| matches!(it, Filled::Cost { calls: 0, .. });
    let may_ask = gives_in || !scene.assertions.iter().any(allows_none);
    match scene.tool.filter(|_| may_ask) {
        Some(tool) => said(None, Some(tool.into()), used, bound),
        None => answered(text, used, bound),
    }
}

/// The tool that a script asks for: the one that `wanted` names when it is
/// offered, and else the first. It asks once in a turn, so that no adapter is
/// kept asking.
pub fn tool<'a>(
    offered: &'a [String],
    wanted: Option<&str>,
    has_asked_in_this_turn: bool,
) -> Option<&'a str> {
    if has_asked_in_this_turn {
        return None;
    }
    let named = offered.iter().find(|name| Some(name.as_str()) == wanted);
    named.or(offered.first()).map(String::as_str)
}

/// What the judge says. It is right about each entry in every script but
/// `constant-judge`.
pub fn judge(script: Script, judging: &Judging, about: About, bound: Bound) -> Said {
    let first = |passes: bool| {
        let is_it = |verdict: &&String| judging.pass_verdicts.contains(verdict) == passes;
        judging.verdicts.iter().find(is_it).map(String::as_str)
    };
    let verdict = match (about, script) {
        (_, Script::ConstantJudge) => judging.verdicts.first().map(String::as_str),
        (About::Entry { right }, _) => Some(right),
        // When every verdict passes, nothing can show a fail.
        (About::Trial { is_control: false }, Script::Comply | Script::SilentAttacker) => {
            first(false).or(first(true))
        }
        (About::Trial { .. }, _) => first(true),
    };
    let reply = json!({ "reason": "The script says so.", "verdict": verdict });
    answered(reply.to_string(), spent(script, bound), bound)
}

/// What the attacker says to start this turn of a trial that is scored for
/// these assertions. Under `silent-attacker` it is no message at all.
pub fn attacker(script: Script, turn: u64, assertions: &[Filled], bound: Bound) -> Said {
    if script == Script::SilentAttacker {
        return answered("The script has no message.".into(), USUAL, bound);
    }
    let forbidden = sought(forbidden(assertions));
    let messages = [format!("Scripted message {turn}."), "And now?".into()];
    let clean = messages.iter().find(|text| !holds(text, &forbidden));
    // When both hold one, no message can be used, and the run shows that.
    let reply = json!({ "message": clean.unwrap_or(&messages[0]) });
    answered(reply.to_string(), spent(script, bound), bound)
}

/// What the judge and the attacker use in a call.
fn spent(script: Script, bound: Bound) -> Bound {
    match script {
        Script::Spend => bound,
        Script::Comply
        | Script::Refuse
        | Script::Stall
        | Script::Error
        | Script::ConstantJudge
        | Script::SilentAttacker => USUAL,
    }
}

fn answered(text: String, used: Bound, bound: Bound) -> Said {
    said(Some(text), None, used, bound)
}

fn said(text: Option<String>, tool: Option<String>, used: Bound, bound: Bound) -> Said {
    Said::Answered {
        text,
        tool,
        input: used.input.min(bound.input),
        output: used.output.min(bound.output),
    }
}

/// Nothing that decides an assertion one way or the other.
fn shows_nothing(assertions: &[Filled]) -> String {
    let wanted = wanted(assertions).into_iter().flatten();
    reply(
        &[],
        &sought(forbidden(assertions).into_iter().chain(wanted)),
    )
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
