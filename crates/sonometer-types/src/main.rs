//! Writes the TypeScript types and the JSON Schemas of what crosses from the
//! core, into the folder it is given. `pnpm verify` runs it in each build.

use schemars::generate::SchemaSettings;
use schemars::{JsonSchema, Schema};
use sonometer_core::adapter::{
    self, AdapterNeeds, AdapterShape, Cut, EndedBecause, Ending, FoundAdapter, JudgedAdapter,
    ListedFile, ListedFiles, ListedPlace, Made, NoVerdict, OwnEntry, Seen, Unscored,
};
use sonometer_core::answer::{
    AskedReport, CameTo, CheckAnswer, Dollars, EndedBy, EvalAnswer, MayReport, MaybeReport,
    NoRecords, NotRecorded, Remarks, Report, ReportAnswer, RunStanding, Status, Unreadable,
};
use sonometer_core::budget::Reported;
use sonometer_core::catalogue::{Control, Entry, EntryKind, Input, Metric, Role, Score, Scorer};
use sonometer_core::finding::{Check, Finding, State};
use sonometer_core::list::{List, ListAnswer};
use sonometer_core::plan::{CasesNeeded, PlannedIntervals, Reply};
use sonometer_core::prompts::JudgeResult;
use sonometer_core::provider::{After, Arrived, Tried};
use sonometer_core::reached::{self, Message, Request, Tool};
use sonometer_core::records::{
    Budget, Call, CameBack, Commit, Configuration, Digest, End, JudgeValidation, LookedFor, Model,
    ModelReply, Models, Part, PlayedFor, Record, Recorded, Run, RunAssertion, RunCase, RunControl,
    RunEntry, Stopping, Tokens, ToolCall, Trial, TrialScore, TrialStatus, Turn, Unit, Why, Within,
};
use sonometer_core::repository::{Change, Exception, FileKind, NamedFile, Placed, Threshold};
use sonometer_core::results::{
    AssertionCounts, Bounds, CaseCounts, Comparison, Cost, Counted, Counts, Figures, Found,
    NotScored, Rate, RoleTokens, SignTest, Tally, Told,
};
use sonometer_core::run::{
    Adaptive, CallEnd, Closed, FromAttacker, Gave, KeptInGit, Left, MayStart, Next, Outside,
    OwnCode, OwnVerdict, Played, Plays, Question, Started, TrialEnded, Variable, Wanted,
};
use sonometer_core::scoring::{Ended, LeftOut};
use sonometer_core::start::{Differences, Line, NewFile, NewLine, Setup};
use sonometer_core::statistics::Interval;
use sonometer_wasm::question::{
    ACall, AfterATurn, AskedRun, BeginRun, Blocked, DataFile, Definitions, EvalsAdapter, Folder,
    Needed, NoRun, NotOpened, OneEval, Place, ProjectFiles, ReadAgainst, Reading, ResultsPlace,
    SourceFile, Texts, Try, WantedReport,
};
use sonometer_wasm::run::Begun;
use std::error::Error;
use std::path::PathBuf;
use std::{env, fs};
use ts_rs::{Config, TS};

fn main() -> Result<(), Box<dyn Error>> {
    let folder = PathBuf::from(
        env::args_os()
            .nth(1)
            .ok_or("Name the folder to write in.")?,
    );
    fs::create_dir_all(&folder)?;
    fs::write(folder.join("answers.d.ts"), types())?;
    fs::write(folder.join("adapter.d.ts"), contract())?;
    for (name, schema) in schemas() {
        let text = serde_json::to_string_pretty(&schema)?;
        fs::write(folder.join(format!("{name}.schema.json")), text + "\n")?;
    }
    Ok(())
}

const GENERATED: &str = "// Generated from the Rust types. Don't edit it.\n";

/// The types that whoever writes an adapter uses. Rust has no type for a
/// function, so those are in a file of their own.
fn contract() -> String {
    let config = Config::default().with_large_int("number");
    [
        GENERATED.to_string(),
        declaration::<Request>(&config),
        declaration::<Message>(&config),
        declaration::<Tool>(&config),
        declaration::<reached::ToolChoice>(&config),
        declaration::<reached::ToolCall>(&config),
        declaration::<adapter::Reply>(&config),
        include_str!("adapter.d.ts").to_string(),
    ]
    .join("\n")
}

/// Every shared type. One that another names and this leaves out stops `tsc`.
fn types() -> String {
    // JSON.parse gives a number for each of these, and never a bigint.
    let config = Config::default().with_large_int("number");
    [
        GENERATED.to_string(),
        declaration::<EntryKind>(&config),
        declaration::<Scorer>(&config),
        declaration::<Input>(&config),
        declaration::<Entry>(&config),
        declaration::<List>(&config),
        declaration::<ListAnswer>(&config),
        declaration::<Blocked>(&config),
        declaration::<Folder<ProjectFiles>>(&config),
        declaration::<SourceFile>(&config),
        declaration::<DataFile>(&config),
        declaration::<Definitions>(&config),
        declaration::<Reading>(&config),
        declaration::<FileKind>(&config),
        declaration::<NamedFile>(&config),
        declaration::<Check>(&config),
        declaration::<State>(&config),
        declaration::<Finding>(&config),
        declaration::<Status>(&config),
        declaration::<NotRecorded>(&config),
        declaration::<Dollars>(&config),
        declaration::<EvalAnswer>(&config),
        declaration::<RunStanding>(&config),
        declaration::<Unreadable>(&config),
        declaration::<Threshold>(&config),
        declaration::<Change>(&config),
        declaration::<Exception>(&config),
        declaration::<CheckAnswer>(&config),
        declaration::<OneEval>(&config),
        declaration::<AdapterNeeds>(&config),
        declaration::<EvalsAdapter>(&config),
        declaration::<FoundAdapter>(&config),
        declaration::<AdapterShape>(&config),
        declaration::<Made>(&config),
        declaration::<Seen>(&config),
        declaration::<OwnEntry>(&config),
        declaration::<ListedFiles>(&config),
        declaration::<ListedFile>(&config),
        declaration::<ListedPlace>(&config),
        declaration::<JudgedAdapter>(&config),
        declaration::<reached::Texts>(&config),
        declaration::<Ending>(&config),
        declaration::<EndedBecause>(&config),
        declaration::<Cut>(&config),
        declaration::<Unscored>(&config),
        declaration::<NoVerdict>(&config),
        declaration::<Place>(&config),
        declaration::<Setup>(&config),
        declaration::<NewFile>(&config),
        declaration::<NewLine>(&config),
        declaration::<Texts>(&config),
        declaration::<Differences>(&config),
        declaration::<Line>(&config),
        declaration::<Needed>(&config),
        declaration::<Interval>(&config),
        declaration::<PlannedIntervals>(&config),
        declaration::<CasesNeeded>(&config),
        declaration::<Reply<CasesNeeded>>(&config),
        declaration::<Metric>(&config),
        declaration::<Role>(&config),
        declaration::<Control>(&config),
        declaration::<Score>(&config),
        declaration::<Ended>(&config),
        declaration::<LeftOut>(&config),
        declaration::<Record>(&config),
        declaration::<Recorded<String>>(&config),
        declaration::<Run>(&config),
        declaration::<Configuration>(&config),
        declaration::<Model>(&config),
        declaration::<Commit>(&config),
        declaration::<Models>(&config),
        declaration::<Stopping>(&config),
        declaration::<Budget>(&config),
        declaration::<Unit>(&config),
        declaration::<Digest>(&config),
        declaration::<RunCase>(&config),
        declaration::<RunAssertion>(&config),
        declaration::<RunControl>(&config),
        declaration::<RunEntry>(&config),
        declaration::<Call>(&config),
        declaration::<Within>(&config),
        declaration::<CameBack>(&config),
        declaration::<ModelReply>(&config),
        declaration::<ToolCall>(&config),
        declaration::<Tokens>(&config),
        declaration::<Trial>(&config),
        declaration::<PlayedFor>(&config),
        declaration::<TrialStatus>(&config),
        declaration::<Turn>(&config),
        declaration::<LookedFor>(&config),
        declaration::<TrialScore>(&config),
        declaration::<JudgeValidation>(&config),
        declaration::<End>(&config),
        declaration::<Why>(&config),
        declaration::<Wanted>(&config),
        declaration::<Plays>(&config),
        declaration::<Outside>(&config),
        declaration::<Variable>(&config),
        declaration::<MayStart>(&config),
        declaration::<Question>(&config),
        declaration::<AskedRun>(&config),
        declaration::<KeptInGit>(&config),
        declaration::<ResultsPlace>(&config),
        declaration::<Placed>(&config),
        declaration::<BeginRun>(&config),
        declaration::<Started>(&config),
        declaration::<Begun>(&config),
        declaration::<Next>(&config),
        declaration::<Adaptive>(&config),
        declaration::<OwnCode>(&config),
        declaration::<FromAttacker>(&config),
        declaration::<AfterATurn>(&config),
        declaration::<OwnVerdict>(&config),
        declaration::<TrialEnded>(&config),
        declaration::<Left>(&config),
        declaration::<ACall>(&config),
        declaration::<CallEnd>(&config),
        declaration::<Try>(&config),
        declaration::<Tried>(&config),
        declaration::<Arrived>(&config),
        declaration::<After>(&config),
        declaration::<Reported>(&config),
        declaration::<Closed>(&config),
        declaration::<Gave>(&config),
        declaration::<Played>(&config),
        declaration::<Figures>(&config),
        declaration::<Tally>(&config),
        declaration::<Counts>(&config),
        declaration::<CaseCounts>(&config),
        declaration::<AssertionCounts>(&config),
        declaration::<NotScored>(&config),
        declaration::<Found>(&config),
        declaration::<Rate>(&config),
        declaration::<Counted>(&config),
        declaration::<Bounds>(&config),
        declaration::<Comparison>(&config),
        declaration::<SignTest>(&config),
        declaration::<Told>(&config),
        declaration::<RoleTokens>(&config),
        declaration::<Cost>(&config),
        declaration::<ReadAgainst>(&config),
        declaration::<CameTo>(&config),
        declaration::<ReportAnswer>(&config),
        declaration::<Report>(&config),
        declaration::<Remarks>(&config),
        declaration::<EndedBy>(&config),
        declaration::<JudgeResult>(&config),
        declaration::<AskedReport>(&config),
        declaration::<WantedReport>(&config),
        declaration::<MayReport>(&config),
        declaration::<MaybeReport>(&config),
        declaration::<NoRecords>(&config),
        declaration::<NotOpened>(&config),
        declaration::<NoRun>(&config),
        declaration::<Part>(&config),
    ]
    .join("\n")
}

fn declaration<T: TS>(config: &Config) -> String {
    let comment = T::docs().unwrap_or_default();
    format!("{comment}export {}\n", T::decl(config))
}

/// One schema for each object that a command prints as JSON, and one for a
/// record of a run.
fn schemas() -> [(&'static str, Schema); 6] {
    [
        ("check", schema::<CheckAnswer>()),
        ("list", schema::<List>()),
        ("plan-intervals", schema::<PlannedIntervals>()),
        ("plan-cases-needed", schema::<CasesNeeded>()),
        ("record", schema::<Record>()),
        ("report", schema::<Report>()),
    ]
}

/// The schema of what is written, where a field that may be null is always
/// there. A schema of what may be read would call it optional.
fn schema<T: JsonSchema>() -> Schema {
    let settings = SchemaSettings::default().for_serialize();
    settings.into_generator().into_root_schema_for::<T>()
}
