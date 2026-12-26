//! The files in `.sonometer/` that describe the repository itself.

mod input;
mod requirements;

use crate::fields::{Fault, Table, file_problem};
use crate::finding::Finding;
pub use input::{Blocked, Definitions, Folder, SourceFile};
use std::collections::BTreeMap;

const ROOT: &str = ".sonometer";
const REQUIREMENTS: &str = ".sonometer/requirements.toml";
const PROJECTS: &str = ".sonometer/projects";

#[derive(Debug)]
pub struct Repository {
    pub findings: Vec<Finding>,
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
            check_file(REQUIREMENTS, &definitions.requirements, requirements::check),
            check_projects(&definitions.projects),
        ]
        .concat(),
    };
    Repository { findings }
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
