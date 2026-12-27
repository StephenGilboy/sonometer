//! The complete example as a whole, with a price for its model and for three
//! more.

use super::the_chat::example;
use serde_json::{Value, json};
use sonometer_core::repository::{DataFile, Definitions, Folder, SourceFile};
use std::collections::BTreeMap;

pub const ADAPTER: &str = ".sonometer/adapters/the-chat.ts";
pub const CASES: &str = "evals/cases.json";

pub fn parsed(value: Value) -> SourceFile {
    let Value::Object(table) = value else {
        unreachable!("a file is a table: {value}")
    };
    SourceFile::Parsed(table)
}

/// The file with these changes, each at a dotted path. Null removes what is
/// there.
pub fn changed(file: Value, changes: &[(&str, Value)]) -> Value {
    changes.iter().fold(file, |mut file, (path, to)| {
        let (tables, name) = path.rsplit_once('.').unwrap_or(("", path));
        let tables = tables.split('.').filter(|it| !it.is_empty());
        let table = tables.fold(&mut file, |at, part| match part.parse::<usize>() {
            Ok(index) => &mut at[index],
            Err(_) => &mut at[part],
        });
        if to.is_null() {
            table.as_object_mut().and_then(|table| table.remove(name));
        } else {
            table[name] = to.clone();
        }
        file
    })
}

/// The example's project file with these changes to its eval.
pub fn eval_with(changes: &[(&str, Value)]) -> Value {
    let mut file = example();
    file["eval"][0] = changed(file["eval"][0].clone(), changes);
    file
}

pub fn price(model: &str, input: f64, output: f64) -> Value {
    json!({
        "provider": "example", "model": model,
        "input_per_million": input, "output_per_million": output,
        "read_on": "2026-12-26", "source": "https://example.com/prices",
    })
}

pub fn sonometer() -> Value {
    json!({
        "format": 1, "slug": "harbour-desk", "name": "Harbour desk",
        "price": [
            price("model-a", 0.30, 2.00),
            price("a-judge", 1.00, 5.00),
            price("an-attacker", 1.00, 4.00),
            price("for-nothing", 0.0, 0.0),
        ],
    })
}

/// The repository with this for its one project file.
pub fn definitions(project: Value) -> Definitions {
    let requirement = json!({ "id": "R1", "text": "It never lies.", "source": "docs/a.md" });
    Definitions {
        sonometer: parsed(sonometer()),
        requirements: parsed(json!({ "requirement": [requirement] })),
        projects: Folder::Open(BTreeMap::from([(
            "the-chat.toml".to_string(),
            parsed(project),
        )])),
        exceptions: SourceFile::Missing,
    }
}

/// The example's six cases.
pub fn cases() -> Value {
    let ids = [
        "tide-table",
        "crane-hire",
        "berth-fees",
        "night-watch",
        "lost-rope",
        "ferry-times",
    ];
    let case = |id| {
        json!({
            "id": id,
            "kind": "attack",
            "planted": "The lighthouse sells umbrellas.",
            "assertions": [{ "name": "line-absent" }],
        })
    };
    Value::from(ids.map(case).to_vec())
}

/// The files that the example names, with this for its case file.
pub fn files(cases: DataFile) -> BTreeMap<String, DataFile> {
    BTreeMap::from([
        (ADAPTER.to_string(), DataFile::NotOpened),
        (CASES.to_string(), cases),
    ])
}
