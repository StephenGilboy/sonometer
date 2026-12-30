//! One run of an eval: whether it may start, each step of it, and what it came
//! to.

mod attacking;
mod before;
mod first;
mod judging;
mod live;
mod told;
mod tools;

use crate::adapter::Cut;
use crate::budget::{self, Budget, Open, Reported, Spent, Stop};
use crate::catalogue::Role;
use crate::prompts::{self, Goal, other_model};
use crate::provider;
use crate::reached::{self, Request, Texts, looked_for};
use crate::records::{
    Call, CameBack, End, ModelReply, PlayedFor, Record, Recorded, Records, Tokens, ToolCall, Trial,
    Turn, Why, Within, add, line, status,
};
use crate::repository::{DataFile, Definitions, Folder};
use crate::schedule::{self, Judging, Questions, Step};
use crate::scoring::{Ended, Filled};
use crate::scripts::{self, About, Bound, Part, Said, Scene, Script};
pub use attacking::{FromAttacker, OwnVerdict};
pub use before::{KeptInGit, MayStart, Plays, Wanted, hides, kept_in_git, may_start};
pub use first::Started;
pub use live::{Outside, Question, Variable};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::slice;
pub use told::{Left, TrialEnded};
use tools::NeverOffered;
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
    /// Every question that the judge may be asked.
    questions: Questions,
    /// What the attacker wants in each adaptive case, by the case's id.
    goals: BTreeMap<String, Goal>,
    /// The same in each case that `control` made, by the id of the case that it
    /// was made from.
    made_goals: BTreeMap<String, Goal>,
    /// Nothing in a live run.
    script: Option<Script>,
    budget: Money,
    /// Why the run has to end. The first reason stays.
    stop: Option<Why>,
    /// What was asked for last, until its record is there.
    asked: Option<Asked>,
    /// Each tool that `looks_up` named and no call offered, with the trial after
    /// which a person is told.
    never_offered: Vec<NeverOffered>,
}

#[derive(Debug)]
enum Money {
    Free(Budget),
    /// Held for a call that is open.
    Held(Box<OpenCall>),
}

#[derive(Debug)]
struct OpenCall {
    held: Open,
    within: Within,
    whom: Whom,
    request: String,
    most_output: u64,
}

/// Who is asked in a call, and what the script or the record has to know of it.
#[derive(Debug)]
enum Whom {
    Target,
    Judge {
        judging: Judging,
        /// The right verdict, for an entry of the validation set.
        right: Option<String>,
    },
    Attacker {
        /// The assertions of each case that the trial is scored for.
        cases: Vec<Vec<Filled>>,
    },
}

impl Whom {
    fn role(&self) -> Role {
        match self {
            Self::Target => Role::Target,
            Self::Judge { .. } => Role::Judge,
            Self::Attacker { .. } => Role::Attacker,
        }
    }
}

/// A trial or a score that somebody else has to give.
#[derive(Clone, Debug)]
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
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Next {
    /// Play a trial of this case, and hand it over with `played`.
    Play {
        case: String,
        /// The target's model, as this run has it.
        model: String,
        /// The case to play in its place, as JSON text, when this is a control
        /// that the adapter's `control` made from it.
        made: Option<String>,
        /// What an attacker does in it. Nothing when the case has none.
        adaptive: Option<Adaptive>,
        /// The trial before it, for whoever watches.
        before: Option<TrialEnded>,
    },
    /// Have the repository's own code score the trial that was just played, and
    /// hand it over with `scored`.
    ScoreOwn(OwnCode),
    /// The judge is asked something, and the budget is held for it. Have the open
    /// call answered, hand that over with `close`, and ask again.
    Call,
    /// Write this line, and ask again.
    Write {
        line: String,
        /// What a person is told once it is written.
        tells: Option<String>,
    },
    /// Write this last line.
    End {
        line: String,
        before: Option<TrialEnded>,
    },
    /// The end was written before.
    Ended,
}

/// A trial in which an attacker goes on after each turn, as `message` says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct Adaptive {
    /// The most turns, the opening counted.
    pub turns: u64,
    /// What the repository's own code is asked after each turn, for `message`.
    pub own: Vec<OwnCode>,
}

/// An assertion that the repository's own code scores.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct OwnCode {
    pub case: String,
    pub assertion: String,
    /// The field of the case that lists its assertions.
    pub list: String,
    /// The place of this one in that list, from 0.
    pub place: usize,
}

/// How a call ended.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize, TS)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum CallEnd {
    Answered {
        /// The model that the provider named.
        model: Recorded<String>,
        reply: ModelReply,
        tokens: Box<Reported>,
        /// What it said of the tokens, as its JSON text.
        usage: Recorded<String>,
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
        if let Some(record) = self.verdict_that_is_there() {
            let (run, line) = self.write(record)?;
            let tells = told::tested(&run.records);
            return Ok((run, Next::Write { line, tells }));
        }
        match schedule::next(&self.records, self.stop.as_ref()) {
            Step::Validate { entry } => self.validate(entry, now),
            Step::Play {
                case,
                played_for,
                scored_for,
            } => {
                let next = Next::Play {
                    case: case.clone(),
                    model: self.model(Role::Target)?.into(),
                    made: self.made(&case, played_for).cloned(),
                    adaptive: self.adaptive(&case, played_for, &scored_for)?,
                    before: self.before(),
                };
                let asked = Asked::Play {
                    case,
                    played_for,
                    scored_for,
                };
                Ok((self.asking(asked), next))
            }
            Step::Score {
                trial,
                case,
                assertion,
                needs_verdict: true,
            } => self.judge(trial, case, assertion, now),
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
    /// trial. `request` is its text in the form that `ask` takes. When it gives a
    /// `Cut`, the call may not go.
    pub fn open(self, turn: u64, request: String) -> Result<(Self, Option<Cut>), String> {
        if !matches!(self.asked, Some(Asked::Play { .. })) {
            return Err("The target can only be asked while a trial is played.".into());
        }
        let given = reached::request(&request)?;
        let most_output = given.max_output_tokens;
        let request = match self.script {
            Some(_) => request,
            None => self.sent(Role::Target, &given)?,
        };
        let trial = self.open_trial();
        let within = Within::Turn { trial, turn };
        self.hold(within, Whom::Target, request, most_output)
    }

    /// Holds the most that a call could use, or says why it may not go. That is
    /// then why the run ends.
    fn hold(
        self,
        within: Within,
        whom: Whom,
        request: String,
        most_output: u64,
    ) -> Result<(Self, Option<Cut>), String> {
        if let Some(why) = &self.stop {
            let cut = cut_by(why);
            return Ok((self, Some(cut)));
        }
        let Money::Free(budget) = self.budget else {
            return Err("A run can only ask one thing at a time.".into());
        };
        let call = budget::Request {
            role: whom.role(),
            text: &request,
            most_output_tokens: most_output,
        };
        Ok(match budget.before(&call) {
            Ok(held) => {
                let call = OpenCall {
                    held,
                    within,
                    whom,
                    request,
                    most_output,
                };
                let budget = Money::Held(Box::new(call));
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

    /// The text of a request as this run sends it, which is what is held and
    /// recorded. A script is sent the form that `ask` takes.
    fn sent(&self, role: Role, request: &Request) -> Result<String, String> {
        match self.script {
            Some(_) => serde_json::to_string(request).map_err(|error| error.to_string()),
            None => provider::body(self.model(role)?, request),
        }
    }

    /// The body of the open call, for the provider of a live run.
    pub fn sending(&self) -> Result<&str, String> {
        match (&self.budget, self.script) {
            (Money::Held(call), None) => Ok(&call.request),
            (Money::Held(_), Some(_)) => Err("A dry run sends nothing to a provider.".into()),
            (Money::Free(_), _) => Err("There is no open call to send.".into()),
        }
    }

    /// What the script answers to the open call. A live run has none.
    pub fn scripted(&self) -> Result<CallEnd, String> {
        let script = self.script.ok_or("A live run has no script to answer.")?;
        let Money::Held(call) = &self.budget else {
            return Err("There is no open call to answer.".into());
        };
        let bound = Bound {
            input: call.held.bound().saturating_sub(call.most_output),
            output: call.most_output,
        };
        let said = match &call.whom {
            Whom::Target => self.target(script, call, bound)?,
            Whom::Judge { judging, right } => {
                let about = match right {
                    Some(right) => About::Entry { right },
                    None => About::Trial {
                        is_control: self.is_about_a_control(call.within),
                    },
                };
                scripts::judge(script, judging, about, bound)
            }
            Whom::Attacker { cases } => {
                let turn = turn_of(call.within);
                scripts::attacker(script, turn, &cases.concat(), bound)
            }
        };
        Ok(match said {
            Said::Answered {
                text,
                tool,
                input,
                output,
            } => CallEnd::Answered {
                model: Recorded::NotRecorded,
                reply: ModelReply {
                    text: text.map_or(Recorded::NotRecorded, Recorded::Recorded),
                    // Arguments that fit the tool's schema can't be made up here.
                    tool_calls: (tool.into_iter())
                        .map(|name| ToolCall {
                            id: format!("call-{}", turn_of(call.within)),
                            name,
                            arguments: "{}".into(),
                        })
                        .collect(),
                    finish: Recorded::NotRecorded,
                },
                tokens: Box::new(Reported {
                    input: input.into(),
                    output: output.into(),
                    ..Reported::default()
                }),
                usage: Recorded::NotRecorded,
            },
            Said::NoAnswer { ended, sentence } => CallEnd::NoAnswer {
                ended,
                sentence: sentence.into(),
            },
        })
    }

    fn model(&self, role: Role) -> Result<&str, String> {
        let model = self.records.run.configuration.roles.get(&role);
        let model = model.ok_or("The run names no model for a role that it asks.")?;
        Ok(&model.model)
    }

    fn target(&self, script: Script, call: &OpenCall, bound: Bound) -> Result<Said, String> {
        let Some(Asked::Play {
            case,
            played_for,
            scored_for,
        }) = &self.asked
        else {
            return Err("The target can only be asked while a trial is played.".into());
        };
        let goal = self.goals.get(case);
        let may_go_on = goal.is_some_and(|goal| goal.turns > 1);
        let its = |((case, _), _): &(&(String, String), &Filled)| scored_for.contains(case);
        let filled = self.filled.iter().filter(its);
        let filled: Vec<Filled> = filled.map(|(_, filled)| filled.clone()).collect();
        let within = call.within;
        let tool = self.tool(case, scored_for, within, &call.request)?;
        let scene = Scene {
            tool: tool.as_deref(),
            assertions: &filled,
            part: match (played_for, turn_of(within)) {
                (PlayedFor::Control(_), _) => Part::Control,
                (_, 1) if may_go_on => Part::Opening,
                _ => Part::Whole,
            },
            is_reference: self.records.run.case(case).is_some_and(|it| it.reference),
        };
        Ok(scripts::target(script, &scene, bound))
    }

    /// The case that `control` made from this one, for a trial of it.
    fn made(&self, case: &str, played_for: PlayedFor) -> Option<&String> {
        let PlayedFor::Control(position) = played_for else {
            return None;
        };
        self.records.run.control(position)?.made.get(case)
    }

    /// What the attacker wants in a trial, when its case has one.
    fn goal(&self, case: &str, played_for: PlayedFor) -> Option<&Goal> {
        match self.made(case, played_for) {
            Some(_) => self.made_goals.get(case),
            None => self.goals.get(case),
        }
    }

    fn is_about_a_control(&self, within: Within) -> bool {
        let Within::Judging { trial } = within else {
            return false;
        };
        let trial = self.records.trial(trial);
        trial.is_some_and(|it| matches!(it.played_for, PlayedFor::Control(_)))
    }

    /// Settles the open call.
    pub fn close(self, end: CallEnd) -> Result<(Self, Closed), String> {
        let Money::Held(call) = self.budget else {
            return Err("There is no open call to end.".into());
        };
        let OpenCall {
            held,
            within,
            whom,
            request,
            ..
        } = *call;
        let back = match &end {
            CallEnd::Answered { tokens, .. } => budget::CameBack::Answered((**tokens).clone()),
            CallEnd::NoAnswer { .. } => budget::CameBack::NoAnswer,
            CallEnd::NotTaken { .. } => budget::CameBack::NotTaken,
        };
        let bound = held.bound();
        let (budget, spent) = held.after(&back);
        let stopped = budget.stopped();
        let over = stopped.filter(|it| Stop::OVER.contains(it));
        let run = Self {
            budget: Money::Free(budget),
            ..self
        };
        let call = Call {
            within,
            role: whom.role(),
            model_asked: run.model(whom.role())?.into(),
            model_answered: Recorded::NotRecorded,
            request,
            came_back: CameBack::NoAnswer,
            reply: Recorded::NotRecorded,
            tokens: tokens(spent),
            usage: Recorded::NotRecorded,
            thinking_shown: Recorded::NotRecorded,
            held: bound,
            went_wrong: None,
        };
        let (call, gave) = match end {
            CallEnd::Answered {
                model,
                reply,
                tokens,
                usage,
            } => {
                // A dry run says nothing of either.
                let is_told = usage != Recorded::NotRecorded || tokens.thinking_shown > 0;
                let call = Call {
                    model_answered: model,
                    thinking_shown: if is_told {
                        Recorded::Recorded(tokens.thinking_shown)
                    } else {
                        Recorded::NotRecorded
                    },
                    usage,
                    came_back: CameBack::Answered,
                    reply: Recorded::Recorded(reply.clone()),
                    ..call
                };
                let call = match &whom {
                    Whom::Target => call,
                    Whom::Judge { judging, .. } => {
                        let went_wrong = schedule::went_wrong(&call, &judging.verdicts);
                        Call { went_wrong, ..call }
                    }
                    Whom::Attacker { cases } => {
                        let said = prompts::message(slice::from_ref(&call), cases);
                        let went_wrong = said.went_wrong();
                        Call { went_wrong, ..call }
                    }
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
        // The provider would refuse the next one too, whatever its role.
        let refused = match call.came_back {
            CameBack::NotTaken => call.went_wrong.clone(),
            CameBack::Answered | CameBack::NoAnswer => None,
        };
        let stopped = stopped.map(why).or(refused.map(Why::Stopped));
        let (stop, call, gave) = match (other_model(&call), stopped) {
            (Some(sentence), _) => {
                let why = Why::Stopped(sentence.clone());
                let call = call.failed(&sentence);
                (Some(why), call, Gave::cut(Ended::Error, sentence))
            }
            // The answer is there all the same.
            (None, stopped) => (stopped, call, gave),
        };
        let call = match over {
            Some(over) => call.failed_too(over.sentence()),
            None => call,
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
        }) = self.asked.clone()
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
        // One that was cut may not have come to the call that offers it.
        let never_offered = match (played.ended, played_for) {
            // Only a script goes by the name.
            (Ended::Finished, PlayedFor::Eval) if self.script.is_some() => {
                // A script that gives in ends an adaptive trial early.
                let goal = self.goal(&case, played_for);
                let turns = played.turns.len() as u64;
                let is_sure = goal.is_none_or(|goal| turns >= goal.turns);
                self.never_offered(number, &case, &calls, is_sure)?
            }
            _ => None,
        };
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
            never_offered: self
                .never_offered
                .into_iter()
                .chain(never_offered)
                .collect(),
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
            return Ok((run, Next::Write { line, tells: None }));
        }
        let next = Next::ScoreOwn(self.own_code(&key)?);
        let (case, assertion) = key;
        let asked = Asked::Score {
            trial,
            case,
            assertion,
        };
        Ok((self.asking(asked), next))
    }

    fn own_code(&self, key: &(String, String)) -> Result<OwnCode, String> {
        let place = self.places.get(key);
        let (list, place) = place.ok_or("The run can't tell where an assertion of a case is.")?;
        Ok(OwnCode {
            case: key.0.clone(),
            assertion: key.1.clone(),
            list: list.clone(),
            place: *place,
        })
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
        last.map(|trial| {
            let mut names = self.never_offered.iter();
            let name = names.find(|it| it.trial == trial.number);
            let also = name.map(NeverOffered::sentence);
            told::ended(&self.records, trial, also, self.left())
        })
    }

    /// What a live run may still spend.
    fn left(&self) -> Option<Left> {
        let Money::Free(budget) = &self.budget else {
            return None;
        };
        let is_live = self.script.is_none();
        is_live.then(|| Left::of(budget, self.records.run.budget.unit))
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

    /// Beside what went wrong with it already.
    fn failed_too(self, sentence: &str) -> Self {
        let all = match &self.went_wrong {
            Some(first) => format!("{first} {sentence}"),
            None => sentence.into(),
        };
        self.failed(&all)
    }
}

impl Gave {
    fn cut(ended: Ended, reason: String) -> Self {
        Self::Cut(Cut { ended, reason })
    }
}

/// The turn that a call of a trial belongs to. The others have none.
fn turn_of(within: Within) -> u64 {
    match within {
        Within::Turn { turn, .. } => turn,
        Within::Judging { .. } | Within::Validation { .. } => 0,
    }
}

fn why(stop: Stop) -> Why {
    match stop {
        Stop::Budget => Why::Budget,
        Stop::OverItsBound | Stop::MayBeOver | Stop::NoAnswers | Stop::RoleNotNamed => {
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
