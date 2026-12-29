//! The files in `.sonometer/` that describe the repository itself.

mod exceptions;
mod hidden;
mod ignored;
mod input;
mod requirements;
mod sonometer;

use crate::cost;
use crate::fields::{Fault, Table, file_problem, listed};
use crate::finding::Finding;
use crate::project::{self, Definition, Known};
pub use crate::project::{Cases, Eval, FileKind, NamedFile, SelectedCase};
use crate::validity;
pub use exceptions::{Change, Exception, Threshold};
pub use hidden::files_hiding_evals;
pub use ignored::{Placed, folder_parts, folders, hidden_by, hidden_folder};
pub use input::{Blocked, DataFile, Definitions, Folder, SourceFile};
pub use sonometer::{CachedInput, Price, Prices};
use std::collections::{BTreeMap, BTreeSet};

const ROOT: &str = ".sonometer";
const SONOMETER: &str = ".sonometer/sonometer.toml";
const REQUIREMENTS: &str = ".sonometer/requirements.toml";
pub(crate) const PROJECTS: &str = ".sonometer/projects";
const EXCEPTIONS: &str = ".sonometer/exceptions.toml";

#[derive(Debug)]
pub struct Repository {
    pub findings: Vec<Finding>,
    /// The folder results are written to. `None` when it can't be told.
    pub results: Option<String>,
    pub prices: Prices,
    /// The ones that count: approved, and with no fault.
    pub exceptions: Vec<Exception>,
    /// Every eval that could be read, by project file and in its order.
    pub evals: Vec<Eval>,
    /// What the validity checks say, eval by eval, in the order of `evals`.
    /// They are answers of their own and not in `findings`.
    pub validity_checks: Vec<Finding>,
    /// The most US dollars that each eval could cost if its token estimates are
    /// right, in the order of `evals`. `None` when that can't be told.
    pub estimated_costs: Vec<Option<f64>>,
    /// What a run of each eval needs of each role, in the order of `evals`.
    pub uses: Vec<Option<Vec<cost::Use>>>,
    /// Whether `.sonometer/` is missing, or a file or folder is there and
    /// can't be read.
    pub has_unread: bool,
    /// The files that may hold an eval with no full id.
    pub files_hiding_evals: Vec<String>,
    /// The id of each requirement that no eval names, or, when they can't all
    /// be told, the files that are the reason.
    pub requirements_not_tested: Result<Vec<String>, Vec<String>>,
}

/// The folder results are written to, from what was found of `sonometer.toml`,
/// or `None` when the file can't be read or `results` has a fault. A file that
/// is missing names none, and there is a usual one for that.
pub(crate) fn results_folder(file: &SourceFile) -> Option<String> {
    match file {
        SourceFile::Missing => sonometer::results(&Table::new()),
        _ => sonometer::results(file.table(SONOMETER).ok()?),
    }
}

/// Every file that the definitions name. The caller looks for each of them,
/// reads all but the adapters, and passes what it found on to
/// `check_repository`.
pub fn named_files(root: &Folder<Definitions>) -> BTreeSet<NamedFile> {
    let Folder::Open(Definitions {
        projects: Folder::Open(files),
        ..
    }) = root
    else {
        return BTreeSet::new();
    };
    files
        .iter()
        .filter_map(|(name, file)| file.table(name).ok())
        .flat_map(project::named_files)
        .collect()
}

/// `found` holds each path from `named_files` where the caller found a file.
pub fn check_repository(
    root: &Folder<Definitions>,
    found: &BTreeMap<String, DataFile>,
) -> Repository {
    let evals = match root {
        Folder::Open(definitions) => evals(&definitions.projects),
        _ => None,
    };
    let evals = evals.as_ref();
    let (sonometer, exceptions) = match root {
        Folder::Open(definitions) => (
            definitions.sonometer.table(SONOMETER).ok(),
            definitions.exceptions.table(EXCEPTIONS).ok(),
        ),
        _ => (None, None),
    };
    // They come first, because one may change what is a problem.
    let exceptions = exceptions
        .map(|table| exceptions::approved(table, evals))
        .unwrap_or_default();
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
            check_projects(definitions, found, &exceptions),
            check_data_files(root, found),
            match definitions.exceptions {
                SourceFile::Missing => Vec::new(),
                _ => check_file(EXCEPTIONS, &definitions.exceptions, |path, table| {
                    exceptions::check(path, table, evals)
                }),
            },
        ]
        .concat(),
    };
    let evals_with_tables = match root {
        Folder::Open(definitions) => evals_with_cases(definitions, found, &exceptions),
        _ => Vec::new(),
    };
    let prices = sonometer.map(sonometer::prices).unwrap_or_default();
    let definitions: Vec<Definition> = evals_with_tables
        .iter()
        .map(|(eval, table)| Definition::new(eval, table, &findings))
        .collect();
    let validity_checks = definitions
        .iter()
        .flat_map(|definition| validity::check(definition, &exceptions))
        .collect();
    let uses: Vec<_> = definitions
        .iter()
        .map(|definition| cost::uses(definition, &exceptions))
        .collect();
    let of_its_own = |uses: &Option<Vec<_>>| cost::of(uses.as_ref()?, &BTreeMap::new(), &prices);
    let estimated_costs = uses.iter().map(of_its_own).collect();
    Repository {
        validity_checks,
        estimated_costs,
        uses,
        has_unread: has_unread(root, found),
        files_hiding_evals: files_hiding_evals(root),
        requirements_not_tested: hidden::requirements_not_tested(root),
        findings,
        results: sonometer.and_then(sonometer::results),
        prices,
        exceptions,
        evals: evals_with_tables
            .into_iter()
            .map(|(eval, _)| eval)
            .collect(),
    }
}

fn has_unread(root: &Folder<Definitions>, found: &BTreeMap<String, DataFile>) -> bool {
    let definitions = match root {
        Folder::Missing | Folder::Blocked(_) => return true,
        Folder::Open(definitions) => definitions,
    };
    let in_projects = match &definitions.projects {
        Folder::Missing => false,
        Folder::Blocked(_) => true,
        Folder::Open(files) => files.values().any(SourceFile::is_unread),
    };
    in_projects
        || definitions.sonometer.is_unread()
        || definitions.requirements.is_unread()
        || definitions.exceptions.is_unread()
        || !check_data_files(root, found).is_empty()
}

/// The files that a run of an eval needs, and whether one of them is there and
/// can't be read.
pub(crate) struct NeededFiles {
    pub paths: BTreeSet<String>,
    pub has_unread: bool,
}

/// `eval` is one that was read, so its project file was too.
pub(crate) fn needed_files(
    root: &Folder<Definitions>,
    found: &BTreeMap<String, DataFile>,
    eval: &Eval,
) -> NeededFiles {
    let id = eval.id.as_deref().unwrap_or_default();
    let named = about_eval(root, found, id, |eval, _| project::files_of(eval));
    let mut data = named.unwrap_or_default();
    data.retain(|file| file.kind != FileKind::Adapter);
    let is_unread = |path: &String| found.get(path).is_some_and(|it| it.value(path).is_err());
    let own = match root {
        Folder::Open(it) => [&it.sonometer, &it.requirements, &it.exceptions]
            .into_iter()
            .any(SourceFile::is_unread),
        _ => true,
    };
    let data = data.into_iter().map(|file| file.path).collect::<Vec<_>>();
    NeededFiles {
        has_unread: own || data.iter().any(is_unread),
        paths: [SONOMETER, REQUIREMENTS, EXCEPTIONS, &eval.file]
            .into_iter()
            .map(str::to_string)
            .chain(data)
            .collect(),
    }
}

fn evals_with_cases<'a>(
    definitions: &'a Definitions,
    found: &BTreeMap<String, DataFile>,
    exceptions: &[Exception],
) -> Vec<(Eval, &'a Table)> {
    let Folder::Open(files) = &definitions.projects else {
        return Vec::new();
    };
    let known = known(definitions, found, exceptions);
    let in_file = |(name, file): (&String, &'a SourceFile)| {
        let table = file.table(name).ok()?;
        let path = format!("{PROJECTS}/{name}");
        Some(project::evals_with_cases(&path, name, table, &known))
    };
    files.iter().filter_map(in_file).flatten().collect()
}

/// An answer about the eval with this full id, or `None` when no such eval can
/// be read. `found` is as in `check_repository`.
pub(crate) fn about_eval<T>(
    root: &Folder<Definitions>,
    found: &BTreeMap<String, DataFile>,
    id: &str,
    answer: impl Fn(&Table, &Known) -> T,
) -> Option<T> {
    let Folder::Open(definitions) = root else {
        return None;
    };
    let Folder::Open(files) = &definitions.projects else {
        return None;
    };
    let (project, _) = id.split_once('/')?;
    let name = format!("{project}.toml");
    let table = files.get(&name)?.table(&name).ok()?;
    let eval = project::eval_of(&name, table, id)?;
    Some(answer(eval, &known(definitions, found, &[])))
}

/// What the project files are compared with.
fn known<'a>(
    definitions: &'a Definitions,
    found: &'a BTreeMap<String, DataFile>,
    exceptions: &'a [Exception],
) -> Known<'a> {
    let requirements = definitions.requirements.table(REQUIREMENTS).ok();
    Known {
        requirements: requirements
            .and_then(requirements::ids)
            .map(BTreeSet::from_iter),
        files: found,
        exceptions,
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

/// Case files and validation sets that can't be read, each once.
fn check_data_files(
    root: &Folder<Definitions>,
    found: &BTreeMap<String, DataFile>,
) -> Vec<Finding> {
    let paths: BTreeSet<String> = named_files(root)
        .into_iter()
        .filter(|file| file.kind != FileKind::Adapter)
        .map(|file| file.path)
        .collect();
    let problem = |path: String| {
        let fault = found.get(&path)?.value(&path).err()?;
        Some(file_problem(&path, fault))
    };
    paths.into_iter().filter_map(problem).collect()
}

/// The full id of every eval, or `None` when they can't all be told.
fn evals(projects: &Folder<BTreeMap<String, SourceFile>>) -> Option<BTreeSet<String>> {
    match projects {
        Folder::Missing => Some(BTreeSet::new()),
        Folder::Blocked(_) => None,
        Folder::Open(files) => {
            let in_file =
                |(name, file): (&String, &SourceFile)| project::evals(name, file.table(name).ok()?);
            let evals: Option<Vec<_>> = files.iter().map(in_file).collect();
            Some(evals?.into_iter().flatten().collect())
        }
    }
}

fn check_projects(
    definitions: &Definitions,
    found: &BTreeMap<String, DataFile>,
    exceptions: &[Exception],
) -> Vec<Finding> {
    let known = known(definitions, found, exceptions);
    match &definitions.projects {
        Folder::Missing => Vec::new(),
        Folder::Blocked(why) => vec![file_problem(PROJECTS, why.fault(PROJECTS, "folder"))],
        Folder::Open(files) => files
            .iter()
            .flat_map(|(name, file)| {
                check_file(&format!("{PROJECTS}/{name}"), file, |path, table| {
                    project::check(path, name, table, &known)
                })
            })
            .collect(),
    }
}

/// What to say to somebody who names an eval that isn't there.
pub(crate) fn no_such_eval(repository: &Repository, eval: &str) -> String {
    let ids: Vec<&str> = repository
        .evals
        .iter()
        .filter_map(|eval| eval.id.as_deref())
        .collect();
    let others = match ids.is_empty() {
        true => "There are none that can be read.".to_string(),
        false => format!("There are: {}.", listed(&ids)),
    };
    let hiding: Vec<&str> = repository
        .files_hiding_evals
        .iter()
        .map(String::as_str)
        .collect();
    let hidden = match hiding.is_empty() {
        true => String::new(),
        false => format!(
            " Others may be hidden by a problem in: {}. Run `sonometer check` to see it.",
            listed(&hiding)
        ),
    };
    format!("There is no eval `{eval}`. {others}{hidden}")
}
