//! The definitions as they are now, which a run is read against.

use super::report::{Beside, status};
use super::words::remarks;
use super::{Dollars, EndedBy, FORMAT, NotRecorded, Report};
use crate::checks_after;
use crate::project::{Configured, configured};
use crate::prompts::{judge_results, prompts};
use crate::records::{Recorded, Records, compared, digest};
use crate::repository::{
    DataFile, Definitions, Exception, Folder, Repository, about_eval, check_repository,
};
use crate::results::figures;
use crate::statistics::StatisticsError;
use std::collections::BTreeMap;

pub struct Today<'a> {
    pub(super) root: &'a Folder<Definitions>,
    pub(super) found: &'a BTreeMap<String, DataFile>,
    hashes: &'a BTreeMap<String, String>,
    pub(super) repository: Repository,
}

impl<'a> Today<'a> {
    /// `root` and `found` are as in `check_repository`. `hashes` holds the hash of
    /// each adapter's file and of each file that a run's `adapter_files` lists, as
    /// they are now and by path, for those that could be read.
    pub fn new(
        root: &'a Folder<Definitions>,
        found: &'a BTreeMap<String, DataFile>,
        hashes: &'a BTreeMap<String, String>,
    ) -> Self {
        Self {
            root,
            found,
            hashes,
            repository: check_repository(root, found),
        }
    }

    /// The report of a run, live or dry.
    ///
    /// # Errors
    ///
    /// As for `figures`.
    pub fn report(&self, records: &Records) -> Result<Report, StatisticsError> {
        let run = &records.run;
        let figures = figures(records, &self.repository.prices)?;
        let now = digest(
            self.root,
            self.found,
            &run.eval,
            &run.adapter_files,
            self.hashes,
            &prompts(),
        );
        let compared = compared(&run.digest, &now);
        let exceptions = self.exceptions(&run.eval);
        let findings = checks_after(records, &figures, exceptions.as_deref().unwrap_or_default());
        let beside = Beside {
            compared: &compared,
            exceptions: exceptions.as_deref(),
            configured: self.configured(&run.eval),
        };
        let is_as_run = compared.changed.is_empty()
            && compared.not_known.is_empty()
            && beside
                .configured
                .as_ref()
                .is_some_and(|it| it.is_of(&run.configuration));
        let not_recorded = Dollars::NotRecorded(NotRecorded::NotRecorded);
        let estimated = self.estimated_cost(&run.eval).filter(|_| is_as_run);
        let end = records.end.as_ref();
        Ok(Report {
            format: FORMAT,
            run: run.id.clone(),
            eval: run.eval.clone(),
            question: self
                .question(&run.eval)
                .map_or(Recorded::NotRecorded, Recorded::Recorded),
            models: run.models.clone(),
            status: status(records, &figures, &findings, &beside),
            remarks: remarks(records, &figures, &self.repository.prices, &beside),
            findings,
            figures,
            judge: judge_results(records),
            roles: run.configuration.roles.clone(),
            parameters: run.configuration.parameters.keys().cloned().collect(),
            commit: run.configuration.commit.clone(),
            started: run.started.clone(),
            ended: end.map_or(Recorded::NotRecorded, |end| {
                Recorded::Recorded(end.at.clone())
            }),
            ended_by: EndedBy::of(end),
            stopping: run.stopping.clone(),
            budget: run.budget.clone(),
            estimated_cost: estimated.map_or(not_recorded, Dollars::Recorded),
            digest: run.digest.clone(),
            changed: compared.changed,
            not_known: compared.not_known,
            exceptions: exceptions.unwrap_or_default(),
        })
    }

    pub(super) fn configured(&self, eval: &str) -> Option<Configured> {
        about_eval(self.root, self.found, eval, |eval, _| configured(eval))?
    }

    fn question(&self, eval: &str) -> Option<String> {
        about_eval(self.root, self.found, eval, |eval, _| {
            Some(eval.get("question")?.as_str()?.to_string())
        })?
    }

    /// The ones that count for an eval, or `None` when their file can't be read.
    fn exceptions(&self, eval: &str) -> Option<Vec<Exception>> {
        let is_read = match self.root {
            Folder::Open(definitions) => !definitions.exceptions.is_unread(),
            Folder::Missing | Folder::Blocked(_) => false,
        };
        let its = self.repository.exceptions.iter();
        let its = its.filter(|it| it.eval == eval).cloned();
        is_read.then(|| its.collect())
    }

    fn estimated_cost(&self, eval: &str) -> Option<f64> {
        let mut evals = self.repository.evals.iter();
        let at = evals.position(|it| it.id.as_deref() == Some(eval))?;
        *self.repository.estimated_costs.get(at)?
    }
}
