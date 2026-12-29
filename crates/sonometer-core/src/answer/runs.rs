//! What was found of the runs in a results folder, eval by eval.

use crate::project::{Configured, FileKind, files_of};
use crate::records::{self, Models, Records, Run, read};
use crate::repository::{Prices, about_eval};
use crate::results::figures;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use ts_rs::TS;

use super::Today;

/// The runs that were found. Of the live ones it keeps the newest with each
/// choice of models and parameters, because the records of a run may be large.
#[derive(Clone, Debug)]
pub struct Runs {
    /// The path of the results folder from the repository's root.
    results: String,
    evals: BTreeMap<String, Found>,
}

/// The runs of one eval, in no order.
#[derive(Clone, Debug, Default)]
pub(super) struct Found {
    pub live: Vec<Records>,
    /// When the newest dry run started, and its id.
    pub dry: Option<(String, String)>,
    pub unreadable: Vec<Unreadable>,
}

/// A folder of a run that can't be read, or one that may hold runs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
pub struct Unreadable {
    /// Its path from the repository's root.
    pub folder: String,
    /// The run's id, which names its folder. Null for a folder that runs would be
    /// in, and that nobody could look into.
    pub run: Option<String>,
    /// Why.
    pub sentence: String,
    /// Whether it may be a live run. It isn't one when its first line is whole and
    /// says that it was dry.
    pub may_be_live: bool,
}

impl Unreadable {
    /// The folder and the reason.
    pub(super) fn told(&self) -> String {
        format!("`{}`: {}", self.folder, self.sentence)
    }
}

/// Why nobody could read what is in the folder of a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum NoRecords {
    /// There is a folder, and no `run.jsonl` in it.
    Missing,
    CannotOpen,
    LeadsOutside,
}

impl Runs {
    /// `results` is the path of the results folder from the repository's root.
    pub fn new(results: &str) -> Self {
        Self {
            results: results.into(),
            evals: BTreeMap::new(),
        }
    }

    /// The run in the folder `<eval>/<run>`, by the bytes of its records.
    pub fn found(&mut self, eval: &str, run: &str, bytes: &[u8]) {
        match read_as(eval, run, bytes) {
            Ok(records) => self.add(records),
            Err((sentence, may_be_live)) => {
                self.cannot_read(eval, Some(run), sentence, may_be_live);
            }
        }
    }

    /// A run of which nobody could read the records. Without `run`, it is the
    /// folder that all runs of this eval are in.
    pub fn not_opened(&mut self, eval: &str, run: Option<&str>, why: NoRecords) {
        let sentence = match run {
            Some(_) => no_records(why),
            None => format!(
                "This folder {}, so nobody knows which runs it holds.",
                match why {
                    NoRecords::LeadsOutside => "leads outside the repository",
                    NoRecords::Missing | NoRecords::CannotOpen => "can't be opened",
                }
            ),
        };
        self.cannot_read(eval, run, sentence, true);
    }

    /// One that was read.
    pub fn add(&mut self, records: Records) {
        // No price can keep them from being worked out.
        if let Err(error) = figures(&records, &Prices::default()) {
            let Run {
                eval, id, models, ..
            } = records.run;
            let sentence = format!("Its figures can't be worked out. {error}");
            return self.cannot_read(&eval, Some(&id), sentence, models == Models::Live);
        }
        let of = self.evals.entry(records.run.eval.clone()).or_default();
        let is_newer = |it: &Records| when(&records.run) > when(&it.run);
        if records.run.models != Models::Live {
            let (at, id) = when(&records.run);
            let its = Some((at.to_string(), id.to_string()));
            of.dry = its.max(of.dry.take());
            return;
        }
        let same = |it: &Records| has_same_choice(&it.run, &records.run);
        match of.live.iter().position(same) {
            Some(at) if is_newer(&of.live[at]) => of.live[at] = records,
            Some(_) => {}
            None => of.live.push(records),
        }
    }

    fn cannot_read(&mut self, eval: &str, run: Option<&str>, sentence: String, may_be_live: bool) {
        let folder = [Some(self.results.as_str()), Some(eval), run];
        let folder: Vec<&str> = folder.into_iter().flatten().collect();
        let of = self.evals.entry(eval.into()).or_default();
        of.unreadable.push(Unreadable {
            folder: folder.join("/"),
            run: run.map(Into::into),
            sentence,
            may_be_live,
        });
    }

    pub(super) fn of(&self, eval: &str) -> Found {
        self.evals.get(eval).cloned().unwrap_or_default()
    }
}

impl Today<'_> {
    /// The files whose hashes the reports of these runs need: what each live run
    /// lists, and the adapter of its eval.
    pub fn files(&self, runs: &Runs) -> BTreeSet<String> {
        let live = runs.evals.values().flat_map(|it| &it.live);
        live.flat_map(|it| self.files_of(it)).collect()
    }

    /// The files whose hashes the report of this run needs.
    pub fn files_of(&self, records: &Records) -> BTreeSet<String> {
        let run = &records.run;
        let named = about_eval(self.root, self.found, &run.eval, |eval, _| files_of(eval));
        let named = named.unwrap_or_default().into_iter();
        let adapter = named.filter(|it| it.kind == FileKind::Adapter);
        let listed = run.adapter_files.iter().cloned();
        listed.chain(adapter.map(|it| it.path)).collect()
    }
}

/// The records in the folder of this run. Otherwise it gives the reason, and
/// whether a live run may be in there.
pub(super) fn read_as(eval: &str, run: &str, bytes: &[u8]) -> Result<Records, (String, bool)> {
    let is_this = |it: &Run| it.eval == eval && it.id == run;
    match read(bytes) {
        Ok(records) if is_this(&records.run) => Ok(records),
        Ok(Records { run: its, .. }) => {
            let sentence = format!(
                "The folder says that this is the run `{run}` of `{eval}`, and its records say `{}` of `{}`.",
                its.id, its.eval
            );
            Err((sentence, true))
        }
        Err(records::Unreadable { sentence, .. }) => {
            // The line that says what the run is.
            let first = bytes.split(|byte| *byte == b'\n').next();
            let first = first.and_then(|line| read(line).ok());
            let is_dry = first.is_some_and(|Records { run, .. }| {
                is_this(&run) && matches!(run.models, Models::Script(_))
            });
            Err((sentence, !is_dry))
        }
    }
}

pub(super) fn no_records(why: NoRecords) -> String {
    match why {
        NoRecords::Missing => "It has no `run.jsonl`, which holds the records of a run.",
        NoRecords::CannotOpen => "Its `run.jsonl` can't be opened, so the run can't be read.",
        NoRecords::LeadsOutside => {
            "It leads outside the repository, or its `run.jsonl` does, so nobody looked at it."
        }
    }
    .into()
}

/// By which one run is newer than another. Each start is a time in one form, so
/// they compare as texts.
pub(super) fn when(run: &Run) -> (&str, &str) {
    (&run.started, &run.id)
}

fn has_same_choice(one: &Run, other: &Run) -> bool {
    let (one, other) = (&one.configuration, &other.configuration);
    one.roles == other.roles && one.parameters == other.parameters
}

/// Whether a run had the definition's own models and parameters.
pub(super) fn is_own(configured: Option<&Configured>, run: &Run) -> bool {
    configured.is_some_and(|it| it.is_of(&run.configuration))
}
