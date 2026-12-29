//! The runs that were found, and what they are read against. TypeScript hands
//! over the records of one run at a time, so no text has to hold them all.

use crate::question::{Reading, definitions, files};
use crate::run::{read, reply};
use crate::{misread, written};
use serde::Serialize;
use sonometer_core::answer::{self, NoRecords, Runs, Today};
use sonometer_core::plan::Reply;
use sonometer_core::records::Records;
use sonometer_core::repository::{DataFile, Definitions, Folder};
use std::collections::BTreeMap;
use wasm_bindgen::prelude::wasm_bindgen;

/// Each function gives a reply as JSON text.
#[wasm_bindgen]
pub struct RunsFound {
    root: Folder<Definitions>,
    found: BTreeMap<String, DataFile>,
    results: String,
    runs: Runs,
    /// The run that was named.
    one: Option<Records>,
}

#[wasm_bindgen]
impl RunsFound {
    /// Takes a `Reading`, and the path of the results folder.
    #[wasm_bindgen(constructor)]
    pub fn new(reading: &str, results: &str) -> Result<Self, String> {
        let Reading { root, files: found } =
            serde_json::from_str(reading).map_err(|error| misread(&error))?;
        Ok(Self {
            root: definitions(root),
            found: files(found),
            results: results.into(),
            runs: Runs::new(results),
            one: None,
        })
    }

    /// Takes the bytes of a run's records.
    pub fn found(&mut self, eval: &str, run: &str, records: &[u8]) {
        self.runs.found(eval, run, records);
    }

    /// A `Reply<null>`. `why` is a `NoRecords`, and without a run it is about the
    /// folder of the eval.
    pub fn not_opened(&mut self, eval: &str, run: Option<String>, why: &str) -> String {
        written(reply(read::<NoRecords>(why).map(|why| {
            self.runs.not_opened(eval, run.as_deref(), why);
        })))
    }

    /// A `Reply<Vec<String>>`: the files whose hashes a report needs.
    pub fn files(&self) -> String {
        self.today(&BTreeMap::new(), |today| {
            Ok(match &self.one {
                Some(records) => today.files_of(records),
                None => today.files(&self.runs),
            })
        })
    }

    /// A `Reply<MaybeReport>` for the run that the eval's status comes from.
    /// `hashes` are those of `ReadAgainst`.
    pub fn newest(&self, eval: &str, hashes: &str) -> String {
        match read(hashes) {
            Err(sentence) => written(Reply::<()>::Refused(sentence)),
            Ok(hashes) => self.today(&hashes, |today| Ok(today.newest(eval, &self.runs))),
        }
    }

    /// A `Reply<CheckAnswer>`, with how each eval stands by its runs.
    pub fn check(&self, hashes: &str) -> String {
        match read(hashes) {
            Err(sentence) => written(Reply::<()>::Refused(sentence)),
            Ok(hashes) => self.today(&hashes, |today| Ok(today.check(&self.runs))),
        }
    }

    /// A `Reply<null>`, which is refused when the run that was named can't be read.
    pub fn open(&mut self, eval: &str, run: &str, records: &[u8]) -> String {
        let read = answer::read_one(&self.results, eval, run, records);
        self.one = None;
        written(reply(read.map(|records| self.one = Some(records))))
    }

    /// A `Reply<String>`: why the run that was named can't be read.
    pub fn cannot_open(&self, eval: &str, run: &str, why: &str) -> String {
        let told = |why| answer::one_not_opened(&self.results, eval, run, why);
        written(reply(read(why).map(told)))
    }

    /// A `Reply<ReportAnswer>` for the run that was opened.
    pub fn opened(&self, hashes: &str) -> String {
        match read(hashes) {
            Err(sentence) => written(Reply::<()>::Refused(sentence)),
            Ok(hashes) => self.today(&hashes, |today| {
                let records = self.one.as_ref().ok_or("No run was opened.")?;
                today.reported(records).map_err(|error| error.to_string())
            }),
        }
    }
}

impl RunsFound {
    fn today<T: Serialize>(
        &self,
        hashes: &BTreeMap<String, String>,
        look: impl FnOnce(&Today) -> Result<T, String>,
    ) -> String {
        written(reply(look(&Today::new(&self.root, &self.found, hashes))))
    }
}
