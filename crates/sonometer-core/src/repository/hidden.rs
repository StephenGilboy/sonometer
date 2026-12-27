//! What can't be told about the evals or the requirements as a whole, and
//! which files are the reason.

use super::{Definitions, Folder, PROJECTS, REQUIREMENTS, ROOT, requirements};
use crate::fields::Table;
use crate::project;
use std::collections::BTreeSet;

/// The files that may hold an eval with no full id.
pub fn files_hiding_evals(root: &Folder<Definitions>) -> Vec<String> {
    match root {
        Folder::Missing | Folder::Blocked(_) => vec![ROOT.into()],
        Folder::Open(definitions) => projects_where(definitions, |name, table| {
            project::full_ids(name, table).is_none()
        }),
    }
}

/// The id of each requirement that no eval names, in the order of the file,
/// or, when they can't all be told, the files that are the reason.
pub fn requirements_not_tested(root: &Folder<Definitions>) -> Result<Vec<String>, Vec<String>> {
    let definitions = match root {
        Folder::Missing | Folder::Blocked(_) => return Err(vec![ROOT.into()]),
        Folder::Open(definitions) => definitions,
    };
    let projects = projects_where(definitions, |_, table| {
        project::named_requirements(table).is_none()
    });
    let table = definitions.requirements.table(REQUIREMENTS).ok();
    let Some(ids) = table.and_then(requirements::all_ids) else {
        return Err([vec![REQUIREMENTS.into()], projects].concat());
    };
    if !projects.is_empty() {
        return Err(projects);
    }
    let named: BTreeSet<&str> = match &definitions.projects {
        Folder::Missing | Folder::Blocked(_) => BTreeSet::new(),
        Folder::Open(files) => {
            let tables = files
                .iter()
                .filter_map(|(name, file)| file.table(name).ok());
            let named = tables.filter_map(project::named_requirements);
            named.flatten().collect()
        }
    };
    let not_named = ids.into_iter().filter(|id| !named.contains(id));
    Ok(not_named.map(str::to_string).collect())
}

/// The project files that can't be read, or that `hide` something.
fn projects_where(definitions: &Definitions, hide: impl Fn(&str, &Table) -> bool) -> Vec<String> {
    match &definitions.projects {
        Folder::Missing => Vec::new(),
        Folder::Blocked(_) => vec![PROJECTS.into()],
        Folder::Open(files) => {
            let names = files.iter().filter(|(name, file)| {
                let table = file.table(name);
                table.map_or(true, |table| hide(name, table))
            });
            names
                .map(|(name, _)| format!("{PROJECTS}/{name}"))
                .collect()
        }
    }
}
