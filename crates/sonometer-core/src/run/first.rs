//! The first record of a run, and what a run needs from its definition.

use super::before::{models_of, start as budget};
use super::{Money, Run, Wanted};
use crate::adapter;
use crate::project::{self, asks};
use crate::prompts::prompts;
use crate::reached::Texts;
use crate::records::{self, Commit, Configuration, FORMAT, Models, Record, Recorded, digest, line};
use crate::repository::{DataFile, Definitions, Folder, about_eval, check_repository};
use crate::schedule::{about, filled, questions};
use crate::scripts::Script;
use serde::Deserialize;
use std::collections::BTreeMap;
use ts_rs::TS;

/// What only the caller knows when a run starts.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Started {
    /// The run's id.
    pub run: String,
    /// In UTC, such as `2026-12-28T19:02:00Z`.
    pub at: String,
    pub commit: Recorded<Commit>,
    /// The paths that the adapter lists.
    pub adapter_files: Vec<String>,
    /// The hash of the adapter's file and of each listed one, by path.
    pub hashes: BTreeMap<String, String>,
    /// The texts that have to reach the target.
    pub texts: Texts,
    /// What a judge is asked for each assertion that the adapter has a question
    /// for, by its name.
    pub questions: BTreeMap<String, String>,
}

pub(super) fn start(
    root: &Folder<Definitions>,
    found: &BTreeMap<String, DataFile>,
    wanted: &Wanted,
    started: Started,
) -> Result<(Run, String), Vec<String>> {
    let eval = &wanted.eval;
    let not_told = |what: &str| {
        let sentence = format!("`{eval}` can't run, because {what} can't be read.");
        move || vec![sentence]
    };
    let asks = about_eval(root, found, eval, asks).ok_or_else(not_told("its definition"))?;
    let about = about(root, found, eval).ok_or_else(not_told("a part of it"))?;
    let filled = filled(root, found, eval).ok_or_else(not_told("an input of its assertions"))?;
    let questions = questions(root, found, eval, &started.questions);
    let questions = questions.ok_or_else(not_told("a question for its judge"))?;
    let places = about_eval(root, found, eval, project::places).flatten();
    let places = places.ok_or_else(not_told("an assertion of its cases"))?;
    let needs = adapter::needs(root, found, eval).ok_or_else(not_told("what its adapter needs"))?;
    let amount = asks.budget.ok_or_else(not_told("its budget"))?;
    let metric = asks.metric.ok_or_else(not_told("its metric"))?;
    let roles = asks.roles.ok_or_else(not_told("its models"))?;
    let roles = models_of(&roles, wanted)?;
    let script = Script::ALL.iter().find(|it| it.name() == wanted.script);
    let script = *script.ok_or_else(not_told("the name of the script"))?;
    let repository = check_repository(root, found);
    let budget = budget(&repository, &roles, &amount)?;
    let Started {
        run,
        at,
        commit,
        adapter_files,
        hashes,
        texts,
        questions: _,
    } = started;
    let digest = digest(root, found, eval, &adapter_files, &hashes, &prompts());
    let not_known: Vec<String> = digest
        .not_known()
        .iter()
        .map(|part| {
            format!(
                "`{eval}` can't run, because this part of it can't be read: {}.",
                part.name()
            )
        })
        .collect();
    if !not_known.is_empty() {
        return Err(not_known);
    }
    let its_own = repository.exceptions.into_iter();
    let first = records::Run {
        format: FORMAT,
        id: run,
        eval: eval.clone(),
        configuration: Configuration {
            roles,
            parameters: needs.parameters,
            commit,
        },
        models: Models::Script(script.name().into()),
        started: at,
        metric,
        stopping: Recorded::Recorded(about.stopping),
        budget: amount,
        digest,
        adapter_files,
        exceptions: its_own.filter(|it| it.eval == *eval).collect(),
        cases: about.cases,
        controls: about.controls,
        validation: about.validation.into_iter().map(|it| it.entry).collect(),
    };
    let line = line(&Record::Run(Box::new(first))).map_err(|error| vec![error.to_string()])?;
    // Whoever reads the run later gets it from this text, so it goes on from
    // what the text says.
    let records = records::read(line.as_bytes()).map_err(|why| vec![why.sentence])?;
    let run = Run {
        records,
        filled,
        places,
        texts,
        questions,
        goals: about.adaptive,
        script,
        budget: Money::Free(budget),
        stop: None,
        asked: None,
    };
    Ok((run, line))
}
