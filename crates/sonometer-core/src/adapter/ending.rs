//! What a trial comes to when something goes wrong while it is played, and an
//! assertion when the code that scores it does.

use super::faults::kept;
use super::{MOST_TURNS, SECONDS};
use crate::scoring::Ended;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Why a trial has ended, but for a call that failed. Whoever made that call
/// says why.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
pub struct Ending {
    /// The turn that was played, or the last one. 0 while `start` was at work.
    pub turn: u32,
    pub why: EndedBecause,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum EndedBecause {
    /// The adapter said `last`.
    Last,
    /// It said `last`, and the target was never asked.
    NeverAsked,
    Threw(String),
    /// `start` returned something else than a function.
    NoTurn,
    /// `turn` returned something else than `{ shown, last }`.
    NothingShown,
    /// The sentence of `reached::request`.
    Refused(String),
    /// `ask` was called when no turn was being played.
    AskedBetweenTurns,
    TooLong,
    TooManyTurns,
}

/// How a trial ended and why, as its record has it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct Cut {
    pub ended: Ended,
    pub reason: String,
}

impl From<Ending> for Cut {
    fn from(Ending { turn, why }: Ending) -> Self {
        let at = match turn {
            0 => "while it prepared the trial".into(),
            turn => format!("in turn {turn}"),
        };
        let (ended, reason) = match why {
            EndedBecause::Last => (
                Ended::Finished,
                "The adapter said that the case has no more turns.".into(),
            ),
            EndedBecause::NeverAsked => (
                Ended::Error,
                "The target was not asked once. Ask it with `ask`, in `start` or in a turn.".into(),
            ),
            EndedBecause::Threw(said) => (
                Ended::Error,
                format!("The adapter threw an error {at}: `{}`.", kept(&said)),
            ),
            EndedBecause::NoTurn => (
                Ended::Error,
                "`start` of the adapter returned something else than a function. Return the one that plays a turn.".into(),
            ),
            EndedBecause::NothingShown => (
                Ended::Error,
                format!(
                    "The adapter returned something else than `{{ shown, last }}` {at}. `shown` is a text, and `last` is true or false."
                ),
            ),
            EndedBecause::Refused(sentence) => (Ended::Error, sentence),
            EndedBecause::AskedBetweenTurns => (
                Ended::Error,
                format!(
                    "The adapter called `ask` when turn {turn} was over, so nothing was sent. Return from a turn only when it has asked everything."
                ),
            ),
            EndedBecause::TooLong => (
                Ended::Limit,
                format!(
                    "The adapter took {SECONDS} seconds or more {at}, without the time in which the target was asked."
                ),
            ),
            EndedBecause::TooManyTurns => (
                Ended::Limit,
                format!("The adapter had not said `last` after {MOST_TURNS} turns."),
            ),
        };
        Cut { ended, reason }
    }
}

/// An own assertion for which its code gave no verdict.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
pub struct Unscored {
    pub assertion: String,
    pub why: NoVerdict,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum NoVerdict {
    Threw(String),
    /// It returned `undefined`, which leaves the verdict to a later turn.
    Nothing,
    /// It returned something else than `{ pass, reason }`.
    NothingScored,
    TooLong,
}

impl Unscored {
    pub fn reason(&self) -> String {
        let why = match &self.why {
            NoVerdict::Threw(said) => format!("it threw an error: `{}`", kept(said)),
            NoVerdict::Nothing => "it returned nothing, also after the last turn".into(),
            NoVerdict::NothingScored => {
                "it returned something else than `{ pass, reason }`, with true or false and a text"
                    .into()
            }
            NoVerdict::TooLong => format!("it was not done after {SECONDS} seconds"),
        };
        format!(
            "The adapter's function for `{}` gave no verdict: {why}.",
            self.assertion
        )
    }
}
