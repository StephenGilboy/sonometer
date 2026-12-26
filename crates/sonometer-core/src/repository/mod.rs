//! The files in `.sonometer/` that describe the repository itself.

mod exceptions;
mod input;
mod requirements;
mod sonometer;

use crate::fields::{Fault, Table, file_problem};
use crate::finding::Finding;
pub use exceptions::{Change, Exception};
pub use input::{Blocked, Definitions, Folder, SourceFile};
pub use sonometer::{Price, Prices};
use std::collections::BTreeMap;

const ROOT: &str = ".sonometer";
const SONOMETER: &str = ".sonometer/sonometer.toml";
const REQUIREMENTS: &str = ".sonometer/requirements.toml";
const PROJECTS: &str = ".sonometer/projects";
const EXCEPTIONS: &str = ".sonometer/exceptions.toml";

#[derive(Debug)]
pub struct Repository {
    pub findings: Vec<Finding>,
    /// The folder results are written to. `None` when it can't be told.
    pub results: Option<String>,
    pub prices: Prices,
    /// The ones that count: approved, and with no fault.
    pub exceptions: Vec<Exception>,
}

pub fn check_repository(root: &Folder<Definitions>) -> Repository {
    let findings = match root {
        Folder::Missing => vec![file_problem(
            ROOT,
            Fault {
                sentence: "There is no `.sonometer` folder here.".into(),
                needs: "Run `sonometer init` to set one up.".into(),
            },
        )],
        Folder::Blocked(why) => vec![file_problem(ROOT, why.fault(ROOT, "folder"))],
        Folder::Open(definitions) => [
            check_file(SONOMETER, &definitions.sonometer, sonometer::check),
            check_file(REQUIREMENTS, &definitions.requirements, requirements::check),
            check_projects(&definitions.projects),
            match definitions.exceptions {
                SourceFile::Missing => Vec::new(),
                _ => check_file(EXCEPTIONS, &definitions.exceptions, exceptions::check),
            },
        ]
        .concat(),
    };
    let (sonometer, exceptions) = match root {
        Folder::Open(definitions) => (
            definitions.sonometer.table(SONOMETER).ok(),
            definitions.exceptions.table(EXCEPTIONS).ok(),
        ),
        _ => (None, None),
    };
    Repository {
        findings,
        results: sonometer.and_then(sonometer::results),
        prices: sonometer.map(sonometer::prices).unwrap_or_default(),
        exceptions: exceptions.map(exceptions::approved).unwrap_or_default(),
    }
}

fn check_file(
    path: &str,
    file: &SourceFile,
    check: impl Fn(&str, &Table) -> Vec<Finding>,
) -> Vec<Finding> {
    match file.table(path) {
        Ok(table) => check(path, table),
        Err(fault) => vec![file_problem(path, fault)],
    }
}

/// Reports what can't be read. What the files say is not looked at here.
fn check_projects(projects: &Folder<BTreeMap<String, SourceFile>>) -> Vec<Finding> {
    match projects {
        Folder::Missing => Vec::new(),
        Folder::Blocked(why) => vec![file_problem(PROJECTS, why.fault(PROJECTS, "folder"))],
        Folder::Open(files) => files
            .iter()
            .flat_map(|(name, file)| {
                check_file(&format!("{PROJECTS}/{name}"), file, |_, _| Vec::new())
            })
            .collect(),
    }
}
