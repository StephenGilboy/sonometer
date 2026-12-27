//! The WebAssembly binding. A function takes plain numbers when its whole
//! question is a few of them, and JSON text otherwise. It returns JSON text,
//! and holds no rule of its own.

use serde::Serialize;
use serde_json::json;
use sonometer_core::plan::{self, Reply};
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

/// JSON text with the fields in the order the types give them. `json!` alone
/// would sort them by name.
fn written<T: Serialize>(reply: Reply<T>) -> String {
    serde_json::to_string(&reply)
        .unwrap_or_else(|error| json!({ "refused": error.to_string() }).to_string())
}
