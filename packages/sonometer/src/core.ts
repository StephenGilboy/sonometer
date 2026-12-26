// The way into Sonometer's rules, which are Rust compiled to WebAssembly.
// Everything crosses as JSON text.
import { definition_format } from "../wasm/sonometer_wasm.js";

/** The definition format the core reads. */
export const definitionFormat = (): number => JSON.parse(definition_format());
