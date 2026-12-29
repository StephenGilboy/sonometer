//! Which report a person asked for, and what to say when there is none.

use super::runs::{Found, no_records, read_as, when};
use super::standing::Stands;
use super::words::{NAMED, few};
use super::{NoRecords, ReportAnswer, Runs, Today, Unreadable};
use crate::records::Records;
use crate::repository::{
    DataFile, Definitions, Folder, Repository, check_repository, folder_parts, no_such_eval,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;

/// The report that a person asked for.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
pub struct AskedReport {
    /// The eval's full id.
    pub eval: String,
    /// The run's id. Without one, it is the run that the eval's status comes from.
    pub run: Option<String>,
}

/// Where to look for the runs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum MayReport {
    /// Why nobody can look, in a sentence or more. The exit code is 2.
    Refused(String),
    Ready {
        /// The path of the results folder, with `/` between its names.
        results: String,
    },
}

/// The report, or why there is none.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum MaybeReport {
    Reported(Box<ReportAnswer>),
    /// Sentences, and the exit code is 2.
    None(Vec<String>),
}

/// Whether the texts that a person typed may become the path of a run. `root`
/// and `found` are as in `check_repository`.
pub fn may_report(
    root: &Folder<Definitions>,
    found: &BTreeMap<String, DataFile>,
    AskedReport { eval, run }: &AskedReport,
) -> MayReport {
    let repository = check_repository(root, found);
    let is_open = matches!(root, Folder::Open(_));
    // The definition of an old run may be gone.
    let may_be_old = is_open && run.is_some() && is_full_id(eval);
    if !is_defined(&repository, eval) && !may_be_old {
        return MayReport::Refused(no_such_eval(&repository, eval));
    }
    if let Some(run) = run.as_ref().filter(|it| !is_run_id(it)) {
        return MayReport::Refused(format!(
            "`{run}` is not the id of a run. One looks like `20261228T190200Z-kqzm`, and a run's folder has it as its name."
        ));
    }
    match results(&repository) {
        MayReport::Refused(why) => {
            MayReport::Refused(format!("{why} Run `sonometer check` to see why."))
        }
        ready => ready,
    }
}

/// Where the runs of every eval are, or why no run can be looked at.
pub fn may_look(root: &Folder<Definitions>, found: &BTreeMap<String, DataFile>) -> MayReport {
    results(&check_repository(root, found))
}

fn results(repository: &Repository) -> MayReport {
    let Some(results) = &repository.results else {
        return MayReport::Refused("The results folder can't be told, because `results` in `.sonometer/sonometer.toml` can't be read, so no run was looked at.".into());
    };
    MayReport::Ready {
        results: folder_parts(results).join("/"),
    }
}

/// Why no run was looked at, when the results folder is there.
pub fn results_not_opened(results: &str, why: NoRecords) -> String {
    let why = match why {
        NoRecords::LeadsOutside => "leads outside the repository",
        NoRecords::Missing | NoRecords::CannotOpen => "can't be opened",
    };
    format!("The results folder `{results}` {why}, so no run was looked at.")
}

/// Why there is no report of the run that was named. `runs` are the ids of those
/// that are there, or none when nobody could look. `root` and `found` are as in `check_repository`.
pub fn no_such_run(
    root: &Folder<Definitions>,
    found: &BTreeMap<String, DataFile>,
    AskedReport { eval, run }: &AskedReport,
    runs: Option<&[String]>,
) -> String {
    let repository = check_repository(root, found);
    if runs.is_some_and(<[_]>::is_empty) && !is_defined(&repository, eval) {
        return no_such_eval(&repository, eval);
    }
    let run = run.as_deref().unwrap_or_default();
    let no = format!("There is no run `{run}` of `{eval}`.");
    let Some(runs) = runs else {
        return format!(
            "{no} The folder of this eval's runs can't be opened, so nobody knows which others there are."
        );
    };
    // Each begins with the time when it started.
    let mut newest = runs.to_vec();
    newest.sort();
    newest.reverse();
    let is_whole = newest.len() <= NAMED;
    newest.truncate(NAMED);
    let others = match few(&newest).filter(|it| !it.is_empty()) {
        None => "It has none in the results folder.".to_string(),
        Some(names) if is_whole => format!("There are: {names}."),
        Some(names) => format!("The newest are: {names}."),
    };
    format!("{no} {others}")
}

/// The records of the run that was named, or why they can't be read. `results`
/// is as in `Runs::new`.
pub fn read_one(results: &str, eval: &str, run: &str, bytes: &[u8]) -> Result<Records, String> {
    read_as(eval, run, bytes).map_err(|(sentence, _)| not_read(results, eval, run, sentence))
}

/// Why there is no report of a run whose records nobody could open.
pub fn one_not_opened(results: &str, eval: &str, run: &str, why: NoRecords) -> String {
    not_read(results, eval, run, no_records(why))
}

fn not_read(results: &str, eval: &str, run: &str, sentence: String) -> String {
    let unreadable = Unreadable {
        folder: format!("{results}/{eval}/{run}"),
        run: Some(run.into()),
        sentence,
        may_be_live: true,
    };
    unreadable.told()
}

impl Today<'_> {
    /// The report of the run that the eval's status comes from, with that status.
    pub fn newest(&self, eval: &str, runs: &Runs) -> MaybeReport {
        let Stands { standing, reported } = self.stands(eval, runs);
        if let Some(reported) = reported {
            return MaybeReport::Reported(Box::new(reported));
        }
        let Found { dry, live, .. } = runs.of(eval);
        let is_told = self.configured(eval).is_some();
        let may_hide = standing.unreadable.iter().any(|it| it.may_be_live);
        let readable = if may_hide { " that can be read" } else { "" };
        let none = format!(
            "No live run of `{eval}`{readable} has the models and parameters of its definition."
        );
        // Otherwise the standing says that no live run counts.
        let none = (is_told || live.is_empty()).then_some(none);
        let other = standing.others.first().map(|it| {
            format!(
                "The newest live run with other models or parameters is `{}`.",
                it.run
            )
        });
        let other = other.filter(|_| is_told);
        let any = live.iter().map(|it| &it.run);
        let any = any
            .max_by_key(|it| when(it))
            .map(|it| format!("The newest live run is `{}`.", it.id));
        let dry = dry.map(|(_, id)| format!("The newest dry run is `{id}`."));
        let has_one = any.is_some() || dry.is_some();
        let how = "Add `--run` and a run's id to see its report.".to_string();
        // A dry one hides no answer.
        let mut unreadable: Vec<&Unreadable> = standing.unreadable.iter().collect();
        unreadable.sort_by_key(|it| !it.may_be_live);
        let unreadable = unreadable.into_iter().take(NAMED).map(Unreadable::told);
        let sentences = [
            none.into_iter().collect(),
            standing.remarks.clone(),
            other.or(any).into_iter().chain(dry).collect(),
            unreadable.collect(),
            has_one.then_some(how).into_iter().collect(),
        ];
        MaybeReport::None(sentences.concat())
    }
}

fn is_defined(repository: &Repository, eval: &str) -> bool {
    let mut ids = repository.evals.iter().filter_map(|it| it.id.as_deref());
    ids.any(|id| id == eval)
}

/// `<project>/<eval>`, which are the names of folders below the results folder.
fn is_full_id(text: &str) -> bool {
    crate::fields::Kind::FullId.fault(&text.into()).is_none()
}

/// The form of a run's id, such as `20261228T190200Z-kqzm`.
fn is_run_id(text: &str) -> bool {
    let is = |at: usize, it: u8| match at {
        8 => it == b'T',
        15 => it == b'Z',
        16 => it == b'-',
        17.. => it.is_ascii_lowercase(),
        _ => it.is_ascii_digit(),
    };
    text.len() == 21 && text.bytes().enumerate().all(|(at, it)| is(at, it))
}
