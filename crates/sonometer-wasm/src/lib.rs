//! The WebAssembly binding. Every function takes JSON text and returns JSON
//! text, and holds no rule of its own.

use wasm_bindgen::prelude::wasm_bindgen;

/// The definition format the core reads, as a JSON number.
#[wasm_bindgen]
pub fn definition_format() -> String {
    sonometer_core::DEFINITION_FORMAT.to_string()
}
