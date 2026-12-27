# The fields of a project file

A project file is TOML, in `.sonometer/projects/`. Its name is the project's `slug` and `.toml`. These are all the fields that Sonometer knows, and `sonometer check` refuses any other.

**Needed** says when to write a field. `No` means that you may leave it out. A field needed `Only with` another is refused without it.

In a header, `<name>` is the name of an assertion, and `<role>` is `target`, `attacker` or `judge`. The names in `[eval.parameters]` and in `inputs` are not in a table here. You choose the first, and `sonometer list` shows the second.

{tables}
