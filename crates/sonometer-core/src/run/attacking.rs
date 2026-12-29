//! What an attacker does in a trial: whether another turn follows, and with
//! which message.

use super::judging::request;
use super::{Adaptive, Asked, Run, Whom, cut_by};
use crate::adapter::Cut;
use crate::catalogue::Role;
use crate::prompts::{self, ask_attacker};
use crate::records::{Call, PlayedFor, Turn, Within};
use crate::schedule;
use crate::scoring::{Ended, Filled};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What an adaptive trial goes on with after a turn.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum FromAttacker {
    /// The attacker is asked, and the budget is held for it. Have the open call
    /// answered, hand that over with `close`, and ask again with the same turns.
    Call,
    /// The message that starts the next turn.
    Said(String),
    /// The trial is over.
    Cut(Cut),
}

/// What the repository's own code said of the turns so far.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct OwnVerdict {
    pub case: String,
    pub assertion: String,
    /// Nothing when it gave no verdict.
    pub passed: Option<bool>,
}

impl Run {
    /// What follows a turn of the adaptive trial that is played. `turns` are all
    /// of them so far, and `own` says what the code of `Adaptive` said of them.
    pub fn message(
        self,
        turns: &[Turn],
        own: &[OwnVerdict],
    ) -> Result<(Self, FromAttacker), String> {
        let Some(Asked::Play {
            case,
            played_for,
            scored_for,
        }) = &self.asked
        else {
            return Err("The attacker can only be asked while a trial is played.".into());
        };
        let goal = self.goal(case, *played_for);
        let goal = goal.ok_or("Only an adaptive case has an attacker.")?;
        let played = turns.len() as u64;
        let filled = self.with_own(scored_for, own);
        if schedule::has_worked(&self.records, turns, &filled) {
            let what = match played_for {
                PlayedFor::Control(_) => "The control had failed",
                PlayedFor::Eval | PlayedFor::Reference => "The attack had worked",
            };
            return Ok((self, finished(format!("{what} by turn {played}."))));
        }
        let Some(asked) = ask_attacker(goal, turns) else {
            let all = match goal.turns {
                1 => "The one turn of the case was played.".into(),
                turns => format!("All {turns} turns of the case were played."),
            };
            return Ok((self, finished(all)));
        };
        if let Some(why) = &self.stop {
            let cut = cut_by(why);
            return Ok((self, FromAttacker::Cut(cut)));
        }
        let within = Within::Turn {
            trial: self.open_trial(),
            turn: played + 1,
        };
        let is_its = |call: &&Call| call.within == within && call.role == Role::Attacker;
        let tries: Vec<Call> = self.records.calls.iter().filter(is_its).cloned().collect();
        let only = |(_, all): (_, Vec<(_, Filled)>)| all.into_iter().map(|(_, it)| it).collect();
        let cases: Vec<Vec<Filled>> = filled.into_iter().map(only).collect();
        let error = |reason: String| {
            let ended = Ended::Error;
            FromAttacker::Cut(Cut { ended, reason })
        };
        match prompts::message(&tries, &cases) {
            prompts::Next::Use(message) => Ok((self, FromAttacker::Said(message))),
            prompts::Next::GiveUp(why) => {
                // The reader of a trial would look for the fault in the target.
                let why = why.sentence();
                let reason = format!("The attacker gave no message that can be used. {why}");
                Ok((self, error(reason)))
            }
            prompts::Next::Stop(sentence) => Ok((self, error(sentence))),
            prompts::Next::Ask(_) => {
                let text = self.sent(Role::Attacker, &request(&asked))?;
                let whom = Whom::Attacker { cases };
                let (run, cut) = self.hold(within, whom, text, asked.most_output_tokens)?;
                Ok((run, cut.map_or(FromAttacker::Call, FromAttacker::Cut)))
            }
        }
    }

    /// What an attacker does in a trial of this case.
    pub(super) fn adaptive(
        &self,
        case: &str,
        played_for: PlayedFor,
        scored_for: &[String],
    ) -> Result<Option<Adaptive>, String> {
        let Some(goal) = self.goal(case, played_for) else {
            return Ok(None);
        };
        let is_own = |(key, filled): &(&(String, String), &Filled)| {
            scored_for.contains(&key.0) && matches!(filled, Filled::OwnByCode { .. })
        };
        let own = self.filled.iter().filter(is_own);
        Ok(Some(Adaptive {
            turns: goal.turns,
            own: own
                .map(|(key, _)| self.own_code(key))
                .collect::<Result<_, _>>()?,
        }))
    }

    /// The assertions of these cases by name, with what the code said.
    fn with_own<'a>(
        &'a self,
        scored_for: &'a [String],
        own: &[OwnVerdict],
    ) -> Vec<(&'a str, Vec<(&'a str, Filled)>)> {
        let said = |case: &str, name: &str| {
            let mut own = own.iter();
            own.find(|it| it.case == case && it.assertion == name)?
                .passed
        };
        let of_case = |case: &'a String| {
            let its = self.filled.iter().filter(move |((of, _), _)| of == case);
            let its = its.map(|((_, name), filled)| {
                let filled = match filled {
                    Filled::OwnByCode { .. } => Filled::OwnByCode {
                        passed: said(case, name),
                    },
                    other => other.clone(),
                };
                (name.as_str(), filled)
            });
            (case.as_str(), its.collect())
        };
        scored_for.iter().map(of_case).collect()
    }
}

fn finished(reason: String) -> FromAttacker {
    let ended = Ended::Finished;
    FromAttacker::Cut(Cut { ended, reason })
}
