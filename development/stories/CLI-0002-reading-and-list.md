---
id: CLI-0002
title: Reading .sonometer/, and sonometer list
status: done
depends_on: [CORE-0003, CORE-0004, CLI-0001]
paths:
  - crates/sonometer-core/src/catalogue/**
  - crates/sonometer-core/src/list/**
  - crates/sonometer-core/src/project/**
  - crates/sonometer-core/src/lib.rs
  - crates/sonometer-core/tests/list*
  - crates/sonometer-types/**
  - crates/sonometer-wasm/**
  - packages/sonometer/**
  - scripts/verify.test.mjs
  - Cargo.toml
  - Cargo.lock
  - pnpm-lock.yaml
---

# Reading `.sonometer/`, and `sonometer list`

## Intent

Someone writing an eval sees every building block they can use, with the ones their own repository has added marked as its own. Behind it is the one reader every command shares, which touches only the files it should.

## What to build

**The reader.** In the folder the command is run in, and never in one above it:

1. Read and parse `sonometer.toml`, `requirements.toml`, `exceptions.toml` and each `.toml` file directly in `projects/`. For each, hand the core its data, or the fact that it is missing, or that it can't be read and why, as CORE-0002 describes.
2. Ask the core which paths the definitions name.
3. Read the case files and validation sets among them, and note which paths exist. The binding parses them. An adapter is looked for and never opened.

Dates and odd numbers cross as `development/decisions/dates-cross-as-text.md` says. A missing `projects/` means no projects, because git doesn't keep an empty folder. A link that leads nowhere can't be read, and is never missing. The reader never writes and holds no rule about a field.

**`sonometer list [--json]`.** Prints the catalogue, then the repository's own assertions, marked. It reads the project files and nothing else, so a fault in any other file doesn't touch it.

- An own assertion is one with `use = "own"` in any project. There is one entry for each different pair of name and scorer, ordered by name and then by the catalogue's order of scorers. One whose scorer is missing or invalid is left out, and so is every one in a file whose `eval` isn't a list of tables. An entry with a misspelt `use` isn't taken for an own one. `sonometer check` reports all of these.
- JSON is `format` (1) and `entries`, with the fields CORE-0003 gives. Plain text shows the same, grouped by kind.
- Exit 0, also where there is no `.sonometer/`, where it prints the catalogue alone.
- When `.sonometer/`, `projects/` or a project file can't be read, it prints what it could read, names the file on standard error and exits 2.
- An unknown argument exits 2, as in CLI-0001.

## Acceptance

1. In a folder with no `.sonometer/`, `list` prints every catalogue entry and exits 0.
2. With an own assertion `marker` scored by code in two evals, it prints one entry for it, marked as the repository's own.
3. With one broken project file and one good one, it prints the good one's own assertions, names the broken file and exits 2.
4. Run in a folder below the one that holds `.sonometer/`, it doesn't find it.
5. The plain text and the JSON hold the same entries. A test compares them.
6. The reader gives the core the same data for a date written with and without quotes, and turns `nan` into text.
7. Files that aren't `.toml`, and folders inside `projects/`, are ignored.
8. With no `projects/` folder, `list` prints the catalogue and exits 0, and the core is told there are no projects.
9. With one project file that is a link leading outside, `list` names it and exits 2, and the core is told it can't be read. The same goes for a linked `projects/`. A link to itself, a folder in a file's place and a file that the system refuses to read are handled the same way. The test makes the refusal up, because the root user can read any file.
10. A case file named by two evals is read once.

## Security

- Given a project file that names a case file outside the repository, by an absolute path or through `..`, when the reader runs, then that file is never opened.
- Given any file or folder the reader would open, `.sonometer/` and everything in it included, that is a symbolic link to somewhere outside the repository, when the reader runs, then it isn't opened, and the core is told that it can't be read. It is never treated as missing. A link that stays inside the repository is followed.
- Given a name or id holding terminal control characters or a line break, when anything is printed as plain text, then they are shown in an escaped form. A finding stays on one line. JSON needs only its own escaping.
- Given an adapter that would write a file if it were loaded, when any command runs, then no file is written.

## Notes

- The TOML parser is a new dependency. Look for one that supports the whole of TOML 1.0, is maintained and brings nothing else with it. Say in the notes how it treats dates and large whole numbers.
