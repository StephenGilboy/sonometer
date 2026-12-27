# Files cross to the core as text

**Chosen.** When TypeScript passes files to the core, each file is a text of its own inside the question. A file in `.sonometer/` is its table, which TypeScript has parsed and written as JSON. A case file or validation set is its own text, and `crates/sonometer-wasm` parses it. `question.rs` there holds the shapes.

**Why.** JavaScript's `JSON.parse` changes data without a word. It reads `1e999` as infinity, which is then written as null, and it rounds a whole number of more than 53 bits. The core's parser keeps whole numbers of up to 64 bits exactly and rounds longer ones. It keeps decimals as JavaScript would, with the feature `float_roundtrip` of `serde_json`. `JSON.parse` also accepts half of a surrogate pair, which the core's own parser refuses. The core's parser gives the line of every mistake too, which Node does only sometimes. And a file that the core can't take, such as one nested too deep, is then one file that isn't valid, and spoils nothing beside it.

**What it costs.** Three things are called invalid JSON though other tools accept them: a number too large for a computer, such as `1e999`, half a surrogate pair, and lists or tables nested 128 deep.

**Turned down.** Parsing TOML in Rust as well, because the crate for it brings several others.

**Would change it.** Case files so large that copying their text into the WebAssembly takes too long, or uses up its memory. 80 MB of bare short numbers does.
