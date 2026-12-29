//! The files that a project file names.

use super::{Known, cases, eval, judge};
use crate::fields::{Fault, Table, items};
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

/// A path that a definition names, as it is written there.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, TS)]
pub struct NamedFile {
    pub path: String,
    pub kind: FileKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum FileKind {
    /// Looked for, and not opened with the others. It is only loaded for a run, and
    /// read for its hash when a report needs that.
    Adapter,
    Cases,
    ValidationSet,
}

/// Every file named by a path with no fault, so none leads outside the
/// repository.
pub fn named_files(table: &Table) -> Vec<NamedFile> {
    let evals = items(table, "eval").unwrap_or_default();
    evals.into_iter().flat_map(files_of).collect()
}

/// Those that one eval names.
pub fn files_of(eval: &Table) -> Vec<NamedFile> {
    let table = |field: &str| eval.get(field).and_then(Value::as_object);
    let files = [
        (eval::adapter(eval), FileKind::Adapter),
        (
            table(cases::CASES.name).and_then(cases::file),
            FileKind::Cases,
        ),
        (
            table(judge::JUDGE.name).and_then(judge::file),
            FileKind::ValidationSet,
        ),
    ];
    let named = |(path, kind): (Option<&str>, FileKind)| {
        let path = path?.to_string();
        Some(NamedFile { path, kind })
    };
    files.into_iter().filter_map(named).collect()
}

/// A file may be there and not be found, when a folder on the way to it
/// can't be opened. So nobody is told that it doesn't exist.
pub fn fault(field: &str, path: &str, known: &Known) -> Option<Fault> {
    (!known.files.contains_key(path)).then(|| Fault {
        sentence: format!("`{field}` names a file that was not found."),
        needs: "Correct the path, or add the file.".into(),
    })
}
