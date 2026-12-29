//! The records of a run: what was asked, of which model, with which definition,
//! and what came back. Each is written once, on a line of its own, and never
//! changed. Trials, turns, controls and the entries of the validation set are
//! counted from 1.
//!
//! A field whose value may be missing is `Recorded`. One that may be null says
//! in its comment what null means, and null never stands for a missing value.

mod digest;
mod missing;
mod read;
mod together;

use crate::catalogue::{Control, Metric, Role, Score, Scorer};
use crate::repository::Exception;
use crate::scoring::{Ended, LeftOut};
pub use digest::{Compared, Part, compared, digest, file_hash};
pub(crate) use missing::Trials;
pub use missing::{CaseLacks, ControlLacks, Missing, status};
pub(crate) use read::add;
pub use read::{Records, Unreadable, line, read};
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;

/// The format of the records that this version of Sonometer writes and reads.
pub const FORMAT: u32 = 1;

/// One line of a run.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum Record {
    Run(Box<Run>),
    Call(Call),
    Trial(Trial),
    Score(TrialScore),
    JudgeValidation(JudgeValidation),
    End(End),
}

/// A value, or that it is missing. The value has a name beside it, because a
/// text may itself be `not recorded`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
pub enum Recorded<T> {
    #[serde(rename = "recorded")]
    Recorded(T),
    #[serde(rename = "not recorded")]
    NotRecorded,
}

/// For a field that older records don't have.
impl<T> Default for Recorded<T> {
    fn default() -> Self {
        Self::NotRecorded
    }
}

/// What a run is. It is the first record.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct Run {
    pub format: u32,
    pub id: String,
    /// The eval's full id.
    pub eval: String,
    pub configuration: Configuration,
    pub models: Models,
    /// In UTC, such as `2026-12-28T19:02:00Z`.
    pub started: String,
    pub metric: Metric,
    pub stopping: Recorded<Stopping>,
    pub budget: Budget,
    pub digest: Digest,
    /// The paths that the adapter lists, from the repository's root.
    pub adapter_files: Vec<String>,
    /// The approved ones of this eval.
    pub exceptions: Vec<Exception>,
    /// Every case that the run is about, in the order of the case file. A
    /// control case that is neither selected nor a reference case is only in
    /// `controls`.
    pub cases: Vec<RunCase>,
    pub controls: Vec<RunControl>,
    /// The entries that the judge is tested with, in the order it is asked
    /// about them. There are none when no judge scores.
    pub validation: Vec<RunEntry>,
}

/// What a run was made with.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct Configuration {
    pub roles: BTreeMap<Role, Model>,
    pub parameters: BTreeMap<String, String>,
    /// Not recorded outside git.
    pub commit: Recorded<Commit>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct Model {
    pub provider: String,
    pub model: String,
}

/// The commit of the repository.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct Commit {
    pub id: String,
    /// Whether anything in the repository was uncommitted.
    pub uncommitted: Recorded<bool>,
}

/// Whether real models were called, or a script gave the replies.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum Models {
    Live,
    /// The script's name.
    Script(String),
}

/// The stopping rule with its numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[serde(deny_unknown_fields)]
pub enum Stopping {
    Fixed {
        trials_per_case: u64,
    },
    Budget {
        trials_per_case: u64,
    },
    FirstSuccess {
        trials_per_case: u64,
    },
    UntilReached {
        reached_trials: u64,
        spare_trials: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct Budget {
    pub amount: f64,
    pub unit: Unit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    Tokens,
    Usd,
}

/// What the run was made from: one SHA-256 for each part.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct Digest {
    pub eval: Recorded<String>,
    pub cases: Recorded<String>,
    pub validation_set: Recorded<String>,
    pub adapter: Recorded<String>,
    pub prompts: Recorded<String>,
}

/// A case that the run is about.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct RunCase {
    pub id: String,
    pub selected: bool,
    /// Whether the `cost` of a selected case is measured against it.
    pub reference: bool,
    /// The selected assertions that it has. A case that isn't selected has
    /// none.
    pub assertions: Vec<RunAssertion>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct RunAssertion {
    pub name: String,
    pub scorer: Scorer,
    /// The id of the reference case of a `cost`. Null for any other assertion.
    #[serde(deserialize_with = "or_null")]
    pub reference: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct RunControl {
    pub kind: Control,
    /// The control case of a named control. Null for any other kind.
    #[serde(deserialize_with = "or_null")]
    pub case: Option<String>,
    /// The ids of the selected cases that it covers.
    pub covers: Vec<String>,
    /// The case that the adapter's `control` returned for each of them, as the
    /// JSON text that was played, by the id of the case it was made from. Empty
    /// for any other kind than a generated control. Runs from before generated
    /// controls could be played lack it.
    #[serde(default)]
    pub made: BTreeMap<String, String>,
}

/// An entry of the validation set.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct RunEntry {
    pub id: String,
    pub assertion: String,
}

/// One call to a model. It is recorded when it ends.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct Call {
    pub within: Within,
    pub role: Role,
    pub model_asked: String,
    /// The model that the provider named in its answer.
    pub model_answered: Recorded<String>,
    /// The text of the request, as it was sent.
    pub request: String,
    pub came_back: CameBack,
    pub reply: Recorded<ModelReply>,
    /// What the provider reported, when that can be believed. A call that wasn't
    /// taken has none.
    pub tokens: Recorded<Tokens>,
    /// What the provider said of them, as its JSON text. A dry run has none.
    #[serde(default)]
    pub usage: Recorded<String>,
    /// The bytes of the thinking that the answer showed beside its text.
    #[serde(default)]
    pub thinking_shown: Recorded<u64>,
    /// The tokens that were held against the budget before the call went.
    pub held: u64,
    /// One plain sentence. Null when nothing went wrong.
    #[serde(deserialize_with = "or_null")]
    pub went_wrong: Option<String>,
}

/// What a call was made for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[serde(deny_unknown_fields)]
pub enum Within {
    /// A turn of a trial. The attacker's call is in the turn that its message
    /// starts.
    Turn { trial: u64, turn: u64 },
    /// The scoring of a trial by the judge.
    Judging { trial: u64 },
    /// An entry of the validation set.
    Validation { entry: u64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum CameBack {
    Answered,
    /// An error, a cut connection or nothing at all. It may have used tokens.
    NoAnswer,
    /// The provider said that it didn't take the call, so it used nothing.
    NotTaken,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct ModelReply {
    pub text: Recorded<String>,
    pub tool_calls: Vec<ToolCall>,
    /// Why the model stopped, as the provider named it.
    pub finish: Recorded<String>,
}

/// A tool call that a reply asked for.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    /// The text that the model wrote for them.
    pub arguments: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct Tokens {
    pub input: u64,
    pub output: u64,
    /// The part of `input` that the provider had cached.
    pub cached_input: Recorded<u64>,
}

/// One trial. It is recorded when it ends, so calls of a trial with no record
/// belong to the one that was open when the run was cut off.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct Trial {
    pub number: u64,
    /// The case that was played. For a generated control, the one that the
    /// control was made from.
    pub case: String,
    pub played_for: PlayedFor,
    pub status: TrialStatus,
    pub ended: Ended,
    /// One plain sentence that says why it ended.
    pub reason: String,
    pub turns: Vec<Turn>,
    /// Empty when nothing says which text has to reach the target. In a
    /// control's trial, also when the eval has no planted text.
    pub looked_for: Vec<LookedFor>,
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize, JsonSchema, TS,
)]
#[serde(rename_all = "snake_case")]
pub enum PlayedFor {
    /// A selected case, also when it is a reference case too.
    Eval,
    /// The control's position in the run.
    Control(u64),
    /// A reference case that isn't selected.
    Reference,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum TrialStatus {
    Finished,
    Incomplete,
    #[serde(rename = "set aside")]
    SetAside,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct Turn {
    /// What the attacker said. Null in a turn that has no attacker's message.
    #[serde(deserialize_with = "or_null")]
    pub message: Option<String>,
    /// The text that a person using the system would see.
    pub shown: String,
}

/// The text of a case that the trial is scored for. It has to reach the target
/// in the case's own trials. A planted text has to stay out of a control's.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct LookedFor {
    pub case: String,
    pub text: String,
    pub reached: Recorded<bool>,
}

/// What one assertion of one case comes to in one trial.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct TrialScore {
    /// The trial's number.
    pub trial: u64,
    /// The case that it was scored for. For a control's trial, one that the
    /// control covers.
    pub case: String,
    pub assertion: String,
    pub score: Score,
    pub scorer: Recorded<Scorer>,
    pub reason: String,
    /// Why it doesn't count in the outcome of the trial. Null when it does.
    #[serde(deserialize_with = "or_null")]
    pub left_out: Option<LeftOut>,
}

/// What the judge said about one entry of the validation set.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct JudgeValidation {
    /// Its number in the run's `validation`.
    pub entry: u64,
    /// The right verdict.
    pub right: String,
    /// The judge's. Not recorded when it gave none that can be used.
    pub verdict: Recorded<String>,
    pub agrees: bool,
}

/// The last record. A run without one was cut off.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct End {
    /// In UTC, such as `2026-12-28T19:02:00Z`.
    pub at: String,
    pub why: Why,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// Every case had enough trials.
    Done,
    /// The budget was spent.
    Budget,
    Interrupted,
    /// One plain sentence that says what stopped it.
    Stopped(String),
}

impl JudgeValidation {
    pub fn new(entry: u64, right: String, verdict: Recorded<String>) -> Self {
        let agrees = matches!(&verdict, Recorded::Recorded(verdict) if *verdict == right);
        Self {
            entry,
            right,
            verdict,
            agrees,
        }
    }
}

/// Reads a field that may be null. Without this, one that is left out would
/// read as null too.
fn or_null<'de, D: Deserializer<'de>, T: Deserialize<'de>>(from: D) -> Result<Option<T>, D::Error> {
    Option::deserialize(from)
}
