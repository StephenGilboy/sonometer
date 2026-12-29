//! One run of an eval: whether it may start, each step of it, and what it came
//! to.

mod after;
mod before;
mod first;
mod told;

use crate::adapter::Cut;
use crate::budget::{self, Budget, Open, Reported, Spent, Stop};
use crate::catalogue::Role;
use crate::prompts::other_model;
use crate::reached::{self, Texts, looked_for};
use crate::records::{
    Call, CameBack, End, ModelReply, PlayedFor, Record, Recorded, Records, Tokens, Trial, Turn,
    Why, Within, add, line, status,
};
use crate::repository::{DataFile, Definitions, Folder};
use crate::schedule::{self, Step};
use crate::scoring::{Ended, Filled};
use crate::scripts::{self, Bound, Part, Said, Scene, Script};
pub use after::{RunAnswer, comes_to};
pub use before::{KeptInGit, MayStart, Wanted, hides, kept_in_git, may_start};
pub use first::Started;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
pub use told::TrialEnded;
use ts_rs::TS;

/// A run that is under way. Each function takes the old one and gives the new
/// one, so that no money goes twice. An error is a mistake of Sonometer's own,
/// and the run can't go on after it.
#[derive(Debug)]
pub struct Run {
    records: Records,
    filled: BTreeMap<(String, String), Filled>,
    /// Where a case has each assertion, as `project::places` gives it.
    places: BTreeMap<(String, String), (String, usize)>,
    texts: Texts,
    script: Script,
    budget: Money,
    /// Why the run has to end. The first reason stays.
    stop: Option<Why>,
    /// What was asked for last, until its record is there.
    asked: Option<Asked>,
}

#[derive(Debug)]
enum Money {
    Free(Budget),
    /// Held for a call that is open.
    Held(OpenCall),
}

#[derive(Debug)]
struct OpenCall {
    held: Open,
    turn: u64,
    request: String,
    most_output: u64,
}

/// A trial or a score that somebody else has to give.
#[derive(Debug)]
enum Asked {
    Play {
        case: String,
        played_for: PlayedFor,
        scored_for: Vec<String>,
    },
    Score {
        trial: u64,
        case: String,
        assertion: String,
    },
}

/// What to do next. Each line has to be written before anything else is done.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Next {
    /// Play a trial of this case, and hand it over with `played`.
    Play {
        case: String,
        /// The trial before it, for whoever watches.
        before: Option<TrialEnded>,
    },
    /// Have the repository's own code score the trial that was just played, and
    /// hand it over with `scored`.
    ScoreOwn {
        case: String,
        assertion: String,
        /// The field of the case that lists its assertions.
        list: String,
        /// The place of this one in that list, from 0.
        place: usize,
    },
    /// Write this score, and ask again.
    Write { line: String },
    /// Write this last line.
    End {
        line: String,
        before: Option<TrialEnded>,
    },
    /// The end was written before.
    Ended,
}

/// How a call ended.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize, TS)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum CallEnd {
    Answered {
        /// The model that the provider named.
        model: Recorded<String>,
        reply: ModelReply,
        tokens: Reported,
    },
    /// It may have been charged.
    NoAnswer { ended: Ended, sentence: String },
    /// The provider said that it didn't take the call.
    NotTaken { sentence: String },
}

/// A call that is over.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct Closed {
    pub line: String,
    pub gave: Gave,
}

/// What a call gives the one who asked.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(untagged)]
pub enum Gave {
    Reply {
        reply: ModelReply,
    },
    /// How the trial ends instead.
    Cut(Cut),
}

/// How a trial went, but for what the run knows itself.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Played {
    pub turns: Vec<Turn>,
    pub ended: Ended,
    pub reason: String,
}

impl Run {
    /// Starts a run that `may_start` calls ready, with the first line of its
    /// records. An error is every reason why it can't start.
    pub fn start(
        root: &Folder<Definitions>,
        found: &BTreeMap<String, DataFile>,
        wanted: &Wanted,
        started: Started,
    ) -> Result<(Self, String), Vec<String>> {
        first::start(root, found, wanted, started)
    }

    /// What to do next. `now` is the time in UTC, such as
    /// `2026-12-28T19:02:00Z`.
    pub fn next(self, now: &str) -> Result<(Self, Next), String> {
        if matches!(self.budget, Money::Held(_)) || self.asked.is_some() {
            return Err("The run was asked for its next step in the middle of one.".into());
        }
        if self.records.end.is_some() {
            return Ok((self, Next::Ended));
        }
        match schedule::next(&self.records, self.stop.as_ref()) {
            Step::Validate { .. } => Err("The run can't ask a judge yet.".into()),
            Step::Play {
                case,
                played_for,
                scored_for,
            } => {
                let before = self.before();
                let next = Next::Play {
                    case: case.clone(),
                    before,
                };
                let asked = Asked::Play {
                    case,
                    played_for,
                    scored_for,
                };
                Ok((self.asking(asked), next))
            }
            Step::Score {
                needs_verdict: true,
                ..
            } => Err("The run can't ask a judge yet.".into()),
            Step::Score {
                trial,
                case,
                assertion,
                ..
            } => self.score(trial, case, assertion),
            Step::End(why) => {
                let before = self.before();
                let at = now.to_string();
                let (run, line) = self.write(Record::End(End { at, why }))?;
                Ok((run, Next::End { line, before }))
            }
        }
    }

    /// Holds the most that a call to the target could use, in this turn of the
    /// trial. `request` is its text as it is sent. When it gives a `Cut`, the
    /// call may not go.
    pub fn open(self, turn: u64, request: String) -> Result<(Self, Option<Cut>), String> {
        if !matches!(self.asked, Some(Asked::Play { .. })) {
            return Err("The target can only be asked while a trial is played.".into());
        }
        if let Some(why) = &self.stop {
            let cut = cut_by(why);
            return Ok((self, Some(cut)));
        }
        let Money::Free(budget) = self.budget else {
            return Err("The target can only be asked one thing at a time.".into());
        };
        let most_output = reached::request(&request)?.max_output_tokens;
        let call = budget::Request {
            role: Role::Target,
            text: &request,
            most_output_tokens: most_output,
        };
        Ok(match budget.before(&call) {
            Ok(held) => {
                let call = OpenCall {
                    held,
                    turn,
                    request,
                    most_output,
                };
                let budget = Money::Held(call);
                (Self { budget, ..self }, None)
            }
            Err(budget) => {
                let why = why(budget.stopped().unwrap_or(Stop::Budget));
                let cut = cut_by(&why);
                let budget = Money::Free(budget);
                (Self { budget, ..self }.stopping(why), Some(cut))
            }
        })
    }

    /// What the script answers to the open call.
    pub fn scripted(&self) -> Result<CallEnd, String> {
        let (Money::Held(call), Some(Asked::Play { scored_for, .. })) = (&self.budget, &self.asked)
        else {
            return Err("There is no open call to answer.".into());
        };
        let its = |((case, _), _): &(&(String, String), &Filled)| scored_for.contains(case);
        let filled = self.filled.iter().filter(its);
        let filled: Vec<Filled> = filled.map(|(_, filled)| filled.clone()).collect();
        let bound = Bound {
            input: call.held.bound().saturating_sub(call.most_output),
            output: call.most_output,
        };
        let scene = Scene {
            assertions: &filled,
            part: Part::Whole,
            is_reference: false,
        };
        Ok(match scripts::target(self.script, &scene, bound) {
            Said::Answered {
                text,
                input,
                output,
            } => CallEnd::Answered {
                model: Recorded::NotRecorded,
                reply: ModelReply {
                    text: Recorded::Recorded(text),
                    tool_calls: Vec::new(),
                    finish: Recorded::NotRecorded,
                },
                tokens: Reported {
                    input: input.into(),
                    output: output.into(),
                    ..Reported::default()
                },
            },
            Said::NoAnswer { ended, sentence } => CallEnd::NoAnswer {
                ended,
                sentence: sentence.into(),
            },
        })
    }

    /// Settles the open call.
    pub fn close(self, end: CallEnd) -> Result<(Self, Closed), String> {
        let Money::Held(OpenCall {
            held,
            turn,
            request,
            ..
        }) = self.budget
        else {
            return Err("There is no open call to end.".into());
        };
        let back = match &end {
            CallEnd::Answered { tokens, .. } => budget::CameBack::Answered(tokens.clone()),
            CallEnd::NoAnswer { .. } => budget::CameBack::NoAnswer,
            CallEnd::NotTaken { .. } => budget::CameBack::NotTaken,
        };
        let bound = held.bound();
        let (budget, spent) = held.after(&back);
        let stopped = budget.stopped();
        let run = Self {
            budget: Money::Free(budget),
            ..self
        };
        let model = run.records.run.configuration.roles.get(&Role::Target);
        let model = model.ok_or("The run names no model for the target.")?;
        let call = Call {
            within: Within::Turn {
                trial: run.open_trial(),
                turn,
            },
            role: Role::Target,
            model_asked: model.model.clone(),
            model_answered: Recorded::NotRecorded,
            request,
            came_back: CameBack::NoAnswer,
            reply: Recorded::NotRecorded,
            tokens: tokens(spent),
            held: bound,
            went_wrong: None,
        };
        let (call, gave) = match end {
            CallEnd::Answered { model, reply, .. } => {
                let call = Call {
                    model_answered: model,
                    came_back: CameBack::Answered,
                    reply: Recorded::Recorded(reply.clone()),
                    ..call
                };
                (call, Gave::Reply { reply })
            }
            CallEnd::NoAnswer { ended, sentence } => {
                (call.failed(&sentence), Gave::cut(ended, sentence))
            }
            CallEnd::NotTaken { sentence } => {
                let call = Call {
                    came_back: CameBack::NotTaken,
                    ..call.failed(&sentence)
                };
                (call, Gave::cut(Ended::Error, sentence))
            }
        };
        let (stop, call, gave) = match (other_model(&call), stopped) {
            (Some(sentence), _) => {
                let why = Why::Stopped(sentence.clone());
                let call = call.failed(&sentence);
                (Some(why), call, Gave::cut(Ended::Error, sentence))
            }
            // The answer is there all the same.
            (None, Some(Stop::OverItsBound)) => {
                let call = call.failed(Stop::OverItsBound.sentence());
                (Some(why(Stop::OverItsBound)), call, gave)
            }
            (None, stopped) => (stopped.map(why), call, gave),
        };
        let (run, line) = run.write(Record::Call(call))?;
        let run = match stop {
            Some(stop) => run.stopping(stop),
            None => run,
        };
        Ok((run, Closed { line, gave }))
    }

    /// The line of the trial that was asked for.
    pub fn played(self, played: Played) -> Result<(Self, String), String> {
        let number = self.open_trial();
        if matches!(self.budget, Money::Held(_)) {
            return Err("A trial can't be over while a call is open.".into());
        }
        let Some(Asked::Play {
            case,
            played_for,
            scored_for,
        }) = self.asked
        else {
            return Err("No trial was asked for.".into());
        };
        let Recorded::Recorded(stopping) = self.records.run.stopping else {
            return Err("The run has no stopping rule.".into());
        };
        let is_its =
            |call: &&Call| matches!(call.within, Within::Turn { trial, .. } if trial == number);
        let calls: Vec<Call> = self.records.calls.iter().filter(is_its).cloned().collect();
        let looked_for = looked_for(&self.texts, played_for, &scored_for, &calls);
        let trial = Trial {
            number,
            case,
            played_for,
            status: status(stopping, played_for, played.ended, &looked_for),
            ended: played.ended,
            reason: played.reason,
            turns: played.turns,
            looked_for,
        };
        Self {
            asked: None,
            ..self
        }
        .write(Record::Trial(trial))
    }

    /// The line of the score that was asked for. `passed` is what the
    /// repository's own code said, or nothing when it gave no verdict.
    pub fn scored(self, passed: Option<bool>) -> Result<(Self, String), String> {
        let Some(Asked::Score {
            trial,
            case,
            assertion,
        }) = self.asked
        else {
            return Err("No score was asked for.".into());
        };
        let filled = Filled::OwnByCode { passed };
        let run = Self {
            asked: None,
            ..self
        };
        run.write_score(trial, &case, &assertion, &filled)
    }

    /// Ends the run as soon as it can be ended. The `Cut` is for the trial that
    /// is played.
    pub fn interrupt(self) -> (Self, Cut) {
        let run = self.stopping(Why::Interrupted);
        let cut = cut_by(run.stop.as_ref().unwrap_or(&Why::Interrupted));
        (run, cut)
    }

    /// The number of the trial that is played, or of the next one.
    fn open_trial(&self) -> u64 {
        self.records.trials.len() as u64 + 1
    }

    fn asking(self, asked: Asked) -> Self {
        Self {
            asked: Some(asked),
            ..self
        }
    }

    /// The first reason stays.
    fn stopping(self, why: Why) -> Self {
        Self {
            stop: Some(self.stop.unwrap_or(why)),
            ..self
        }
    }

    fn score(self, trial: u64, case: String, assertion: String) -> Result<(Self, Next), String> {
        let key = (case, assertion);
        let filled = self.filled.get(&key).cloned();
        let filled = filled.ok_or("The run has no inputs for one of its assertions.")?;
        let played = self.records.trial(trial);
        // The code never sees a trial that was cut. Its score is incomplete,
        // whatever the code would say.
        let is_whole = played.is_some_and(|trial| trial.ended == Ended::Finished);
        if !(is_whole && matches!(filled, Filled::OwnByCode { .. })) {
            let (run, line) = self.write_score(trial, &key.0, &key.1, &filled)?;
            return Ok((run, Next::Write { line }));
        }
        let place = self.places.get(&key).cloned();
        let (list, place) = place.ok_or("The run can't tell where an assertion of a case is.")?;
        let (case, assertion) = key;
        let next = Next::ScoreOwn {
            case: case.clone(),
            assertion: assertion.clone(),
            list,
            place,
        };
        let asked = Asked::Score {
            trial,
            case,
            assertion,
        };
        Ok((self.asking(asked), next))
    }

    fn write_score(
        self,
        trial: u64,
        case: &str,
        assertion: &str,
        filled: &Filled,
    ) -> Result<(Self, String), String> {
        let score = schedule::score(&self.records, trial, case, assertion, filled);
        let score = score.ok_or("The run can't score one of its assertions.")?;
        self.write(Record::Score(score))
    }

    /// The last trial. Each one is asked for once, because another follows it
    /// or the end does.
    fn before(&self) -> Option<TrialEnded> {
        let last = self.records.trials.last();
        last.map(|trial| told::ended(&self.records, trial))
    }

    /// The line of a record, once it is seen to fit those before it. So nothing
    /// is written that couldn't be read back.
    fn write(self, record: Record) -> Result<(Self, String), String> {
        let line = line(&record).map_err(|error| error.to_string())?;
        let records = add(Some(self.records), record, 0)
            .map_err(|_| "A record doesn't fit those before it.".to_string())?;
        Ok((Self { records, ..self }, line))
    }
}

impl Call {
    fn failed(self, sentence: &str) -> Self {
        Self {
            went_wrong: Some(sentence.into()),
            ..self
        }
    }
}

impl Gave {
    fn cut(ended: Ended, reason: String) -> Self {
        Self::Cut(Cut { ended, reason })
    }
}

fn why(stop: Stop) -> Why {
    match stop {
        Stop::Budget => Why::Budget,
        Stop::OverItsBound | Stop::NoAnswers | Stop::RoleNotNamed => {
            Why::Stopped(stop.sentence().into())
        }
    }
}

/// How a trial ends that is played when the run has to end.
fn cut_by(why: &Why) -> Cut {
    let (ended, reason) = match why {
        Why::Budget => (Ended::Budget, Stop::Budget.sentence()),
        Why::Stopped(sentence) => (Ended::Error, sentence.as_str()),
        Why::Interrupted | Why::Done => (Ended::Interrupted, "The run was interrupted."),
    };
    Cut {
        ended,
        reason: reason.into(),
    }
}

fn tokens(spent: Spent) -> Recorded<Tokens> {
    match spent {
        Spent::Reported(tokens) => Recorded::Recorded(Tokens {
            input: tokens.input,
            output: tokens.output,
            cached_input: match tokens.cached_input {
                Some(cached) => Recorded::Recorded(cached),
                None => Recorded::NotRecorded,
            },
        }),
        Spent::Bound(_) | Spent::Nothing => Recorded::NotRecorded,
    }
}
