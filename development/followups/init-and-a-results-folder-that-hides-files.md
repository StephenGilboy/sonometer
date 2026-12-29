# `init` and a results folder that hides files

**For:** whoever next changes `sonometer init`.

A results folder may not hold the definitions, or a file that they name: git ignores everything in it. `sonometer run` refuses both, with `hidden_by` in the core's `repository/ignored.rs`. `sonometer init` knows only the first. With `results = "evals"` and a case file at `evals/cases.json`, it adds `evals/` to `.gitignore`, and git then never offers a new case file.

`setup` gets only `sonometer.toml`. To know the named files, it needs the project files too, so `init` would have to read them first.
