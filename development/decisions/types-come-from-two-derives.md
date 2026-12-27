# The shared types come from two derives

**Chosen.** A Rust type that crosses to TypeScript, or that a command prints as JSON, derives `Serialize`, `JsonSchema` (`schemars`) and `TS` (`ts-rs`). `crates/sonometer-types` writes them into `packages/sonometer/types/` in each build: one file of TypeScript types, and one JSON Schema for each object a command prints.

A field is renamed with a serde setting and never with one of `schemars` or `ts-rs`, so that the JSON, the schema and the type agree.

**Why.** Each type is written once. The core may not write files, so a program beside it does.

**Turned down.** Making the TypeScript from the JSON Schema, which needs an npm package with eight more behind it. A build option that leaves the two derives out of the WebAssembly, which is the same size either way.

**Would change it.** A serde setting that the two read differently, or either crate no longer being kept up.
