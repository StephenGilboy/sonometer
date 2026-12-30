//! What TypeScript found when it looked for the files, as it crosses to the
//! core. Each file crosses as a text of its own, so that one that can't be
//! read spoils no other: development/decisions/files-cross-as-text.md.

use serde::Deserialize;
use sonometer_core::adapter::FoundAdapter;
use sonometer_core::answer::{AskedReport, NoRecords};
use sonometer_core::list::Projects;
use sonometer_core::provider::Tried;
use sonometer_core::records::Turn;
use sonometer_core::repository as core;
use sonometer_core::run::{OwnVerdict, Started, Wanted};
use std::collections::BTreeMap;
use ts_rs::TS;

/// A folder that is not there, was not opened, or holds this.
#[derive(Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Folder<T> {
    Missing,
    Blocked(Blocked),
    Open(T),
}

/// Why something that is there was not opened.
#[derive(Clone, Copy, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Blocked {
    CannotOpen,
    LeadsOutside,
}

/// A file in `.sonometer/`.
#[derive(Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SourceFile {
    Missing,
    Blocked(Blocked),
    /// The line of the mistake, when the parser gives it.
    NotToml {
        line: Option<usize>,
    },
    /// Its table, written as JSON.
    Json(String),
}

/// A file that a definition names and that was found.
#[derive(Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum DataFile {
    /// Only an adapter.
    NotOpened,
    Blocked(Blocked),
    /// It isn't even text.
    NotText,
    /// Its own text, which may not be JSON.
    Text(String),
}

/// The files in `projects/`, by file name.
pub type ProjectFiles = BTreeMap<String, SourceFile>;

/// What `.sonometer/` holds.
#[derive(Deserialize, TS)]
pub struct Definitions {
    pub sonometer: SourceFile,
    pub requirements: SourceFile,
    pub projects: Folder<ProjectFiles>,
    pub exceptions: SourceFile,
}

/// `.sonometer/`, and each file that the definitions name and that was found.
#[derive(Deserialize, TS)]
pub struct Reading {
    pub root: Folder<Definitions>,
    pub files: BTreeMap<String, DataFile>,
}

/// The eval with this full id.
#[derive(Deserialize, TS)]
pub struct OneEval {
    pub reading: Reading,
    pub eval: String,
}

/// The definitions that a run is read against.
#[derive(Deserialize, TS)]
pub struct ReadAgainst {
    pub reading: Reading,
    /// The hash of each adapter's file and of each file that a run lists, by path,
    /// for those that could be read.
    pub hashes: BTreeMap<String, String>,
}

/// The report that somebody asks for.
#[derive(Deserialize, TS)]
pub struct WantedReport {
    pub reading: Reading,
    pub asked: AskedReport,
}

/// A results folder that is there and that nobody could look into.
#[derive(Deserialize, TS)]
pub struct NotOpened {
    pub results: String,
    pub why: NoRecords,
}

/// The run that was named, and the ids of those that are there. They are null when
/// nobody could look.
#[derive(Deserialize, TS)]
pub struct NoRun {
    pub reading: Reading,
    pub asked: AskedReport,
    pub runs: Option<Vec<String>>,
}

/// A run that somebody asks for.
#[derive(Deserialize, TS)]
pub struct AskedRun {
    pub reading: Reading,
    pub wanted: Wanted,
}

/// A results folder, and what git has to keep, each with where it really is.
#[derive(Deserialize, TS)]
pub struct ResultsPlace {
    pub results: String,
    pub is_at: String,
    pub kept: Vec<core::Placed>,
    /// The `unread` of `KeptInGit`.
    pub unread: Vec<String>,
}

/// A run that may start, with what only TypeScript knows.
#[derive(Deserialize, TS)]
pub struct BeginRun {
    pub reading: Reading,
    pub wanted: Wanted,
    pub started: Started,
}

/// A call that the target is to be asked.
#[derive(Deserialize, TS)]
pub struct ACall {
    pub turn: u64,
    /// The request in the form that `ask` takes.
    pub request: String,
}

/// A try to make a call, after so many that the provider was too busy for.
#[derive(Deserialize, TS)]
pub struct Try {
    pub tried: Tried,
    pub refusals: usize,
}

/// The turns so far of an adaptive trial, and what the repository's own code
/// said of them.
#[derive(Deserialize, TS)]
pub struct AfterATurn {
    pub turns: Vec<Turn>,
    pub own: Vec<OwnVerdict>,
}

/// The adapter that was found for one eval.
#[derive(Deserialize, TS)]
pub struct EvalsAdapter {
    pub reading: Reading,
    pub eval: String,
    pub adapter: FoundAdapter,
}

/// Where `sonometer init` runs, and what it found of `sonometer.toml`.
#[derive(Deserialize, TS)]
pub struct Place {
    pub folder_name: String,
    pub sonometer: SourceFile,
}

/// The text of a file that is there, and the one that `init` would write.
#[derive(Deserialize, TS)]
pub struct Texts {
    pub there: String,
    pub wanted: String,
}

/// The text of a file that is there, and a line that it needs.
#[derive(Deserialize, TS)]
pub struct Needed {
    pub there: String,
    pub line: String,
}

impl<T> Folder<T> {
    fn cross<U>(self, inside: impl FnOnce(T) -> U) -> core::Folder<U> {
        match self {
            Self::Missing => core::Folder::Missing,
            Self::Blocked(why) => core::Folder::Blocked(why.into()),
            Self::Open(it) => core::Folder::Open(inside(it)),
        }
    }
}

impl From<Blocked> for core::Blocked {
    fn from(why: Blocked) -> Self {
        match why {
            Blocked::CannotOpen => Self::CannotOpen,
            Blocked::LeadsOutside => Self::LeadsOutside,
        }
    }
}

impl From<SourceFile> for core::SourceFile {
    fn from(file: SourceFile) -> Self {
        match file {
            SourceFile::Missing => Self::Missing,
            SourceFile::Blocked(why) => Self::Blocked(why.into()),
            SourceFile::NotToml { line } => Self::NotToml { line },
            // A line of this JSON would be no line of the file.
            SourceFile::Json(text) => {
                serde_json::from_str(&text).map_or(Self::NotToml { line: None }, Self::Parsed)
            }
        }
    }
}

impl From<DataFile> for core::DataFile {
    fn from(file: DataFile) -> Self {
        match file {
            DataFile::NotOpened => Self::NotOpened,
            DataFile::Blocked(why) => Self::Blocked(why.into()),
            DataFile::NotText => Self::NotJson { line: None },
            DataFile::Text(text) => match serde_json::from_str(&text) {
                Ok(value) => Self::Parsed(value),
                Err(error) => Self::NotJson {
                    line: Some(error.line()),
                },
            },
        }
    }
}

impl From<Definitions> for core::Definitions {
    fn from(definitions: Definitions) -> Self {
        Self {
            sonometer: definitions.sonometer.into(),
            requirements: definitions.requirements.into(),
            projects: definitions.projects.cross(files),
            exceptions: definitions.exceptions.into(),
        }
    }
}

/// `.sonometer/`, as the core takes it.
pub fn definitions(root: Folder<Definitions>) -> core::Folder<core::Definitions> {
    root.cross(Into::into)
}

/// Only the project files, as `sonometer_core::list` takes them.
pub fn projects(root: Folder<Folder<ProjectFiles>>) -> Projects {
    root.cross(|projects| projects.cross(files))
}

/// Files by name or path, as the core takes them.
pub fn files<T: Into<U>, U>(files: BTreeMap<String, T>) -> BTreeMap<String, U> {
    let file = |(name, file): (String, T)| (name, file.into());
    files.into_iter().map(file).collect()
}
