# A repeated key in a case file isn't noticed

**For:** whoever next changes how case files are read.

With `{"id": "a", "id": "b"}` in a case file, the JSON parser keeps `b` and says nothing, as most parsers do. The person may have meant `a`. TOML refuses a repeated key, so a definition can't have one. The review of the plan for CLI-0002 found this, in `development/reviews/CLI-0002-plan-1.toml`. To notice it, `crates/sonometer-wasm/src/question.rs` would need its own reading of objects.
