//! What the caller found when it looked for the files.

use crate::fields::{Fault, Table};
use serde_json::Value;
use std::collections::BTreeMap;

pub enum Folder<T> {
    Missing,
    Blocked(Blocked),
    Open(T),
}

pub enum SourceFile {
    Missing,
    Blocked(Blocked),
    /// The line of the mistake, when the parser gives it.
    NotToml {
        line: Option<usize>,
    },
    Parsed(Table),
}

/// A file that a definition names and the caller found. For a path that is
/// only an adapter, any of these says that it is there. For a case file or a
/// validation set, the content counts.
#[derive(Clone)]
pub enum DataFile {
    /// Right for an adapter. Any other file counts as one that can't be opened.
    NotOpened,
    Blocked(Blocked),
    /// The line of the mistake, when the parser gives it.
    NotJson {
        line: Option<usize>,
    },
    Parsed(Value),
}

/// Why a file or folder that is there was not opened.
#[derive(Clone, Copy)]
pub enum Blocked {
    CannotOpen,
    LeadsOutside,
}

/// What `.sonometer/` holds.
pub struct Definitions {
    pub sonometer: SourceFile,
    pub requirements: SourceFile,
    /// The files in `projects/`, by file name.
    pub projects: Folder<BTreeMap<String, SourceFile>>,
    pub exceptions: SourceFile,
}

impl Blocked {
    /// `what` is "file" or "folder".
    pub(super) fn fault(self, path: &str, what: &str) -> Fault {
        match self {
            Blocked::CannotOpen => Fault {
                sentence: format!("`{path}` cannot be opened, so nothing in it was checked."),
                needs: format!("Make sure it is a {what} that you have permission to read."),
            },
            Blocked::LeadsOutside => Fault {
                sentence: format!(
                    "`{path}` is a link that leads outside the repository, so it was not opened."
                ),
                needs: "Replace the link with what it leads to.".into(),
            },
        }
    }
}

impl SourceFile {
    /// Whether it is there and can't be read.
    pub(crate) fn is_unread(&self) -> bool {
        match self {
            SourceFile::Missing | SourceFile::Parsed(_) => false,
            SourceFile::Blocked(_) | SourceFile::NotToml { .. } => true,
        }
    }

    pub(super) fn table(&self, path: &str) -> Result<&Table, Fault> {
        match self {
            SourceFile::Parsed(table) => Ok(table),
            SourceFile::Missing => Err(Fault {
                sentence: format!("`{path}` is missing."),
                needs: "Create this file.".into(),
            }),
            SourceFile::Blocked(blocked) => Err(blocked.fault(path, "file")),
            SourceFile::NotToml { line } => Err(not_valid(path, "TOML", *line)),
        }
    }
}

impl DataFile {
    pub(crate) fn value(&self, path: &str) -> Result<&Value, Fault> {
        match self {
            DataFile::Parsed(value) => Ok(value),
            DataFile::NotOpened => Err(Blocked::CannotOpen.fault(path, "file")),
            DataFile::Blocked(blocked) => Err(blocked.fault(path, "file")),
            DataFile::NotJson { line } => Err(not_valid(path, "JSON", *line)),
        }
    }
}

fn not_valid(path: &str, language: &str, line: Option<usize>) -> Fault {
    let place = line.map_or(String::new(), |line| format!(" on line {line}"));
    Fault {
        sentence: format!("`{path}` is not valid {language}{place}, so nothing in it was checked."),
        needs: format!("Correct the {language}."),
    }
}
