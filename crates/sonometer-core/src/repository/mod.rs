//! The files in `.sonometer/` that describe the repository itself.

mod exceptions;
mod input;
mod requirements;
mod sonometer;

use crate::fields::{Fault, Table, file_problem};
use crate::finding::Finding;
use crate::project;
pub use exceptions::{Change, Exception};
pub use input::{Blocked, Definitions, Folder, SourceFile};
pub use sonometer::{Price, Prices};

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
            check_projects(definitions),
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

fn check_projects(definitions: &Definitions) -> Vec<Finding> {
    let requirements = definitions.requirements.table(REQUIREMENTS).ok();
    let requirements = requirements.and_then(requirements::ids);
    match &definitions.projects {
        Folder::Missing => Vec::new(),
        Folder::Blocked(why) => vec![file_problem(PROJECTS, why.fault(PROJECTS, "folder"))],
        Folder::Open(files) => files
            .iter()
            .flat_map(|(name, file)| {
                check_file(&format!("{PROJECTS}/{name}"), file, |path, table| {
                    project::check(path, name, table, requirements.as_ref())
                })
            })
            .collect(),
    }
}
