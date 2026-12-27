# The field tables come from `init`

**Chosen.** The tables of a project file's fields are written by `sonometer init` into `.sonometer/skills/write-an-eval/fields.md`. The core makes the text from the same lists that `sonometer check` takes its fields from. No build step writes them, and no copy is in this repository. This replaces what `types-are-generated-when-built.md` said of them.

**Why.** What a reader is shown and what the check accepts come from one version of the program and can't drift apart. A new field is in the tables with no edit. `SKILL.md` stays a file that only people write.

**Turned down.** A build step that writes them into `SKILL.md`, which leaves a generated part in a file that people edit. A committed copy with a test, which needs an edit for each new field.

**Would change it.** Somebody who needs the tables without running `init`.
