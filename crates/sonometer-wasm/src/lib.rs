//! The WebAssembly binding. A function takes plain numbers when its whole
//! question is a few of them, and JSON text otherwise. It returns JSON text,
//! and holds no rule of its own.

pub mod question;
pub mod run;
pub mod runs;

use question::{
    AskedRun, EvalsAdapter, Needed, NoRun, NotOpened, OneEval, Place, ReadAgainst, Reading,
    ResultsPlace, Texts, Try, WantedReport,
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::json;
use sonometer_core::adapter::{self, Cut, Ending, Unscored};
use sonometer_core::answer;
use sonometer_core::list;
use sonometer_core::plan::{self, Reply};
use sonometer_core::provider;
use sonometer_core::reached;
use sonometer_core::repository;
use sonometer_core::run as run_rules;
use sonometer_core::start;
use wasm_bindgen::prelude::wasm_bindgen;

/// The definition format the core reads, as a JSON number.
#[wasm_bindgen]
pub fn definition_format() -> String {
    sonometer_core::DEFINITION_FORMAT.to_string()
}

/// A `Reply<PlannedIntervals>`.
#[wasm_bindgen]
pub fn plan_intervals(cases: f64, trials: f64, rate: Option<f64>) -> String {
    written(Reply::from(plan::intervals(cases, trials, rate)))
}

/// A `Reply<CasesNeeded>`.
#[wasm_bindgen]
pub fn plan_cases_needed(width: f64) -> String {
    written(Reply::from(plan::cases_needed(width)))
}

/// A `Reply<ListAnswer>` to a `Folder<Folder<ProjectFiles>>`.
#[wasm_bindgen]
pub fn list(question: &str) -> String {
    answered(question, |root| list::list(&question::projects(root)))
}

/// A `Reply<Vec<NamedFile>>` to a `Folder<Definitions>`: every file that the
/// definitions name.
#[wasm_bindgen]
pub fn named_files(question: &str) -> String {
    answered(question, |root| {
        repository::named_files(&question::definitions(root))
    })
}

/// A `Reply<CheckAnswer>` to a `Reading`.
#[wasm_bindgen]
pub fn check(question: &str) -> String {
    answered(question, |reading: Reading| {
        let root = question::definitions(reading.root);
        answer::answer(&root, &question::files(reading.files))
    })
}

/// A `Reply<Setup>` to a `Place`.
#[wasm_bindgen]
pub fn setup(question: &str) -> String {
    answered(question, |place: Place| {
        start::setup(&place.folder_name, &place.sonometer.into())
    })
}

/// A `Reply<Differences>` to `Texts`.
#[wasm_bindgen]
pub fn differences(question: &str) -> String {
    answered(question, |Texts { there, wanted }| {
        start::differences(&there, &wanted)
    })
}

/// A `Reply<Option<String>>` to a `Needed`: what to put at the end of the file.
#[wasm_bindgen]
pub fn addition(question: &str) -> String {
    answered(question, |Needed { there, line }| {
        start::addition(&there, &line)
    })
}

/// A `Reply<Option<AdapterNeeds>>` to a `OneEval`.
#[wasm_bindgen]
pub fn adapter_needs(question: &str) -> String {
    answered(question, |OneEval { reading, eval }| {
        let root = question::definitions(reading.root);
        adapter::needs(&root, &question::files(reading.files), &eval)
    })
}

/// A `Reply<Option<JudgedAdapter>>` to an `EvalsAdapter`.
#[wasm_bindgen]
pub fn judged_adapter(question: &str) -> String {
    answered(question, |of: EvalsAdapter| {
        let root = question::definitions(of.reading.root);
        let files = question::files(of.reading.files);
        adapter::judged(&root, &files, &of.eval, &of.adapter)
    })
}

/// A `Reply<String>` to the JSON of what `ask` was given: the request as it is
/// sent.
#[wasm_bindgen]
pub fn request(given: &str) -> String {
    written(match reached::request(given) {
        Ok(request) => match serde_json::to_string(&request) {
            Ok(text) => Reply::Answer(text),
            Err(error) => Reply::Refused(error.to_string()),
        },
        Err(sentence) => Reply::Refused(sentence),
    })
}

/// A `Reply<Cut>` to an `Ending`.
#[wasm_bindgen]
pub fn ending(question: &str) -> String {
    answered(question, |ending: Ending| Cut::from(ending))
}

/// A `Reply<String>` to an `Unscored`: the reason why there is no verdict.
#[wasm_bindgen]
pub fn no_verdict(question: &str) -> String {
    answered(question, |unscored: Unscored| unscored.reason())
}

/// A `Reply<MayStart>` to an `AskedRun`.
#[wasm_bindgen]
pub fn may_start(question: &str) -> String {
    answered(question, |AskedRun { reading, wanted }| {
        let root = question::definitions(reading.root);
        run_rules::may_start(&root, &question::files(reading.files), &wanted)
    })
}

/// A `Reply<KeptInGit>` to a `Folder<Definitions>`: what a results folder must
/// not hide.
#[wasm_bindgen]
pub fn kept_in_git(question: &str) -> String {
    answered(question, |root| {
        run_rules::kept_in_git(&question::definitions(root))
    })
}

/// A `Reply<Option<String>>` to a `ResultsPlace`: why nothing can be written
/// there.
#[wasm_bindgen]
pub fn hides(question: &str) -> String {
    answered(question, |it: ResultsPlace| {
        run_rules::hides(&it.results, &it.is_at, it.kept, &it.unread)
    })
}

/// A `Reply<After>` to a `Try`: what to do after a try to make a call.
#[wasm_bindgen]
pub fn after(question: &str) -> String {
    answered(question, |Try { tried, refusals }| {
        provider::after(&tried, refusals)
    })
}

/// A `Reply<CameTo>` to the bytes of a run's records and a `ReadAgainst`.
#[wasm_bindgen]
pub fn came_to(records: &[u8], question: &str) -> String {
    let ReadAgainst { reading, hashes } = match serde_json::from_str(question) {
        Ok(question) => question,
        Err(error) => return written(Reply::<()>::Refused(misread(&error))),
    };
    let root = question::definitions(reading.root);
    let found = question::files(reading.files);
    written(match answer::came_to(&root, &found, &hashes, records) {
        Ok(answer) => Reply::Answer(answer),
        Err(sentence) => Reply::Refused(sentence),
    })
}

/// A `Reply<MayReport>` to a `WantedReport`.
#[wasm_bindgen]
pub fn may_report(question: &str) -> String {
    answered(question, |WantedReport { reading, asked }| {
        let root = question::definitions(reading.root);
        answer::may_report(&root, &question::files(reading.files), &asked)
    })
}

/// A `Reply<MayReport>` to a `Reading`: where the runs of every eval are.
#[wasm_bindgen]
pub fn may_look(question: &str) -> String {
    answered(question, |reading: Reading| {
        let root = question::definitions(reading.root);
        answer::may_look(&root, &question::files(reading.files))
    })
}

/// A `Reply<String>` to a `NotOpened`: why no run was looked at.
#[wasm_bindgen]
pub fn results_not_opened(question: &str) -> String {
    answered(question, |NotOpened { results, why }| {
        answer::results_not_opened(&results, why)
    })
}

/// A `Reply<String>` to a `NoRun`: that it isn't there, and which ones are.
#[wasm_bindgen]
pub fn no_such_run(question: &str) -> String {
    answered(question, |it: NoRun| {
        let root = question::definitions(it.reading.root);
        let found = question::files(it.reading.files);
        answer::no_such_run(&root, &found, &it.asked, it.runs.as_deref())
    })
}

/// The SHA-256 of a file's content, in hexadecimal.
#[wasm_bindgen]
pub fn file_hash(content: &[u8]) -> String {
    sonometer_core::records::file_hash(content)
}

/// The types of a question are generated for TypeScript, so one that can't be
/// read is a mistake in Sonometer itself.
fn answered<Q: DeserializeOwned, A: Serialize>(question: &str, answer: impl Fn(Q) -> A) -> String {
    written(match serde_json::from_str(question) {
        Ok(question) => Reply::Answer(answer(question)),
        Err(error) => Reply::Refused(misread(&error)),
    })
}

fn misread(error: &serde_json::Error) -> String {
    format!("Sonometer misread its own question: {error}.")
}

/// JSON text with the fields in the order the types give them. `json!` alone
/// would sort them by name.
fn written<T: Serialize>(reply: Reply<T>) -> String {
    serde_json::to_string(&reply)
        .unwrap_or_else(|error| json!({ "refused": error.to_string() }).to_string())
}
