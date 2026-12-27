# Files cross to the core as text

**Chosen.** When TypeScript passes files to the core, each file is a text of its own inside the question. A file in `.sonometer/` is its table, which TypeScript has parsed and written as JSON. A case file or validation set is its own text, and `crates/sonometer-wasm` parses it. `question.rs` there holds the shapes.

**Why.** JavaScript's `JSON.parse` changes data without a word. It reads `1e999` as infinity, which is then written as null, and it rounds a long whole number. It also accepts half of a surrogate pair, which the core's own parser refuses. That parser gives the line of every mistake too, which Node does only sometimes. And a file that the core can't take, such as one nested too deep, is then one file that isn't valid, and spoils nothing beside it.

**Turned down.** Parsing TOML in Rust as well, because the crate for it brings several others.

**Would change it.** Case files so large that copying their text into the WebAssembly takes too long.
