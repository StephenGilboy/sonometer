//! Writes the TypeScript types and the JSON Schemas of what crosses from the
//! core, into the folder it is given. `pnpm verify` runs it in each build.

use schemars::{Schema, schema_for};
use sonometer_core::plan::{CasesNeeded, PlannedIntervals, Reply};
use sonometer_core::statistics::Interval;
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
fn schemas() -> [(&'static str, Schema); 2] {
    [
        ("plan-intervals", schema_for!(PlannedIntervals)),
        ("plan-cases-needed", schema_for!(CasesNeeded)),
    ]
}
