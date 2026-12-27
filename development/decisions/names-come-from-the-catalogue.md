# Names come from the catalogue

**Chosen.** The names of assertions, their inputs, scorers, roles, metrics, stopping rules, controls and scores are written once, in `crates/sonometer-core/src/catalogue/names.rs`. The rest of the core takes them from there:

- A field that holds one is checked with its `NAMES`, as in `Kind::OneOf(Metric::NAMES)`.
- A rule that depends on one matches on the enum with no catch-all, so a new value doesn't compile until every rule has an answer for it.
- `name()` gives the name of one value, to look it up in a table or to write a field such as `roles.judge`.
- What a catalogue assertion needs comes from `inputs()`, `fields()` and `scorer()`.

Two things still have to be written by hand, so each gets a test:

- A sentence that lists the names, such as a field's `needs`. The test checks that it holds every one of `NAMES`.
- A table of the fields `question`, `verdicts` and `pass_verdicts`. The test compares it with `fields()`.

**Why.** What the catalogue shows and what the checks accept can't drift apart. A misspelt name in a rule doesn't compile.

**Would change it.** A repository that may add a scorer, role or metric of its own.
