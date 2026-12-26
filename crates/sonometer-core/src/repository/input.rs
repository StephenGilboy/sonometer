//! What the caller found when it looked for the files.

use crate::fields::{Fault, Table};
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
    pub(super) fn table(&self, path: &str) -> Result<&Table, Fault> {
        match self {
            SourceFile::Parsed(table) => Ok(table),
            SourceFile::Missing => Err(Fault {
                sentence: format!("`{path}` is missing."),
                needs: "Create this file.".into(),
            }),
            SourceFile::Blocked(blocked) => Err(blocked.fault(path, "file")),
            SourceFile::NotToml { line } => {
                let place = line.map_or(String::new(), |line| format!(" on line {line}"));
                Err(Fault {
                    sentence: format!(
                        "`{path}` is not valid TOML{place}, so nothing in it was checked."
                    ),
                    needs: "Correct the TOML.".into(),
                })
            }
        }
    }
}
