//! Writes the TypeScript types and the JSON Schemas of what crosses from the
//! core, into the folder it is given. `pnpm verify` runs it in each build.

use schemars::generate::SchemaSettings;
use schemars::{JsonSchema, Schema};
use sonometer_core::answer::{CheckAnswer, Dollars, EvalAnswer, NotRecorded, Status};
use sonometer_core::catalogue::{Entry, EntryKind, Input, Scorer};
use sonometer_core::finding::{Check, Finding, State};
use sonometer_core::list::{List, ListAnswer};
use sonometer_core::plan::{CasesNeeded, PlannedIntervals, Reply};
use sonometer_core::repository::{Change, Exception, FileKind, NamedFile, Threshold};
use sonometer_core::start::{Differences, Line, NewFile, NewLine, Setup};
use sonometer_core::statistics::Interval;
use sonometer_wasm::question::{
    Blocked, DataFile, Definitions, Folder, Needed, Place, ProjectFiles, Reading, SourceFile, Texts,
};
use std::error::Error;
use std::path::PathBuf;
use std::{env, fs};
use ts_rs::{Config, TS};

fn main() -> Result<(), Box<dyn Error>> {
    let folder = PathBuf::from(
        env::args_os()
            .nth(1)
            .ok_or("Name the folder to write in.")?,
    );
    fs::create_dir_all(&folder)?;
    fs::write(folder.join("answers.d.ts"), types())?;
    for (name, schema) in schemas() {
        let text = serde_json::to_string_pretty(&schema)?;
        fs::write(folder.join(format!("{name}.schema.json")), text + "\n")?;
    }
    Ok(())
}

/// Every shared type. One that another names and this leaves out stops `tsc`.
fn types() -> String {
    // JSON.parse gives a number for each of these, and never a bigint.
    let config = Config::default().with_large_int("number");
    [
        "// Generated from the Rust types. Don't edit it.\n".to_string(),
        declaration::<EntryKind>(&config),
        declaration::<Scorer>(&config),
        declaration::<Input>(&config),
        declaration::<Entry>(&config),
        declaration::<List>(&config),
        declaration::<ListAnswer>(&config),
        declaration::<Blocked>(&config),
        declaration::<Folder<ProjectFiles>>(&config),
        declaration::<SourceFile>(&config),
        declaration::<DataFile>(&config),
        declaration::<Definitions>(&config),
        declaration::<Reading>(&config),
        declaration::<FileKind>(&config),
        declaration::<NamedFile>(&config),
        declaration::<Check>(&config),
        declaration::<State>(&config),
        declaration::<Finding>(&config),
        declaration::<Status>(&config),
        declaration::<NotRecorded>(&config),
        declaration::<Dollars>(&config),
        declaration::<EvalAnswer>(&config),
        declaration::<Threshold>(&config),
        declaration::<Change>(&config),
        declaration::<Exception>(&config),
        declaration::<CheckAnswer>(&config),
        declaration::<Place>(&config),
        declaration::<Setup>(&config),
        declaration::<NewFile>(&config),
        declaration::<NewLine>(&config),
        declaration::<Texts>(&config),
        declaration::<Differences>(&config),
        declaration::<Line>(&config),
        declaration::<Needed>(&config),
        declaration::<Interval>(&config),
        declaration::<PlannedIntervals>(&config),
        declaration::<CasesNeeded>(&config),
        declaration::<Reply<CasesNeeded>>(&config),
    ]
    .join("\n")
}

fn declaration<T: TS>(config: &Config) -> String {
    let comment = T::docs().unwrap_or_default();
    format!("{comment}export {}\n", T::decl(config))
}

/// One schema for each object that a command prints as JSON.
fn schemas() -> [(&'static str, Schema); 4] {
    [
        ("check", schema::<CheckAnswer>()),
        ("list", schema::<List>()),
        ("plan-intervals", schema::<PlannedIntervals>()),
        ("plan-cases-needed", schema::<CasesNeeded>()),
    ]
}

/// The schema of what is written, where a field that may be null is always
/// there. A schema of what may be read would call it optional.
fn schema<T: JsonSchema>() -> Schema {
    let settings = SchemaSettings::default().for_serialize();
    settings.into_generator().into_root_schema_for::<T>()
}
