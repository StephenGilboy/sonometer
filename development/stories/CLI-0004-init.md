---
id: CLI-0004
title: sonometer init
status: done
depends_on: [CLI-0003]
paths:
  - crates/sonometer-core/src/start/**
  - crates/sonometer-core/src/repository/**
  - crates/sonometer-core/tests/**
  - crates/sonometer-types/**
  - crates/sonometer-wasm/**
  - packages/sonometer/**
---

# `sonometer init`

## Intent

Someone adds Sonometer to a repository with one command, gets a setup that passes its own check, and can run the command again at any time without losing anything they wrote.

## What to build

**`sonometer init`**, in the folder it is run in:

- `.sonometer/sonometer.toml` with `format = 1`, a `slug`, a `name` and a commented `[[price]]`.
- `.sonometer/requirements.toml` and `.sonometer/exceptions.toml`, each with one commented example.
- `.sonometer/projects/` and `.sonometer/adapters/`, empty.
- The skills, under `.sonometer/skills/`. CLI-0005 writes them. This story copies whatever skill files the package holds, which may be none yet.
- The results folder as a line in `.gitignore`: `.sonometer/results/`, or the folder that `results` names in a `sonometer.toml` that is already there and can be read. A folder at the root gets a `/` in front, because `out/` would also ignore `src/out/`. What git takes for a pattern is escaped. A folder that would hide the definitions or skills gets no line, and a note says so.
- One line in `AGENTS.md`, exactly: `Before measuring how a model behaves, read .sonometer/skills/.`

`.gitignore` and `AGENTS.md` are created when missing. When they exist, the line is added at the end, on a line of its own, unless it is already there. It gets the line ends that the file has.

**The name and slug.** `name` is the folder's name, or `repository` when that is blank. `slug` is made from it: lower-case, every run of other characters that aren't `a` to `z` or `0` to `9` turned into one hyphen, then anything before the first letter and any hyphen at the end removed. If nothing is left, it is `repository`. The rule is in the core.

**Files that are already there.** It never overwrites one. If a file differs from what `init` would write, it leaves it, prints its path and what differs, at most 10 lines of each kind, and carries on. Line ends are no difference, because git changes them itself. It prints each thing it wrote. The exit code is 0.

**What is in the way.** When it can't write or compare something, it says which and why, carries on with the rest and exits 2. That covers a link that leads outside or nowhere, a file where a folder should be, and a write that the system refuses. A `.gitignore` that is a link is left too, because git doesn't read one. An `AGENTS.md` that is a link inside the folder is followed.

**Somebody else writing at the same time** keeps their text. A new file is made only where nothing is, and a line is only ever added at the end. The one instant that is left, when a part of a failed write is taken back, is in the notes.

**Help for every command.** `sonometer <command> --help` says what the command does, what it takes and what its exit codes mean, does nothing else and exits 0.

## Acceptance

1. In an empty folder it writes everything above. A second run changes no byte of any file and says that nothing changed.
2. `sonometer check` straight after it exits 0 and says there are no evals.
3. An edited `requirements.toml` is left as it is, and the output shows what differs.
4. An `AGENTS.md` with other text, with or without a line break at its end, keeps all of it and gains one line. The same goes for `.gitignore`.
5. These folder names give these slugs: `Harbour Desk` gives `harbour-desk`, `my_app.v2` gives `my-app-v2`, `2nd-try` gives `nd-try`, `Café Notes` gives `caf-notes`, `日本` gives `repository`.
6. A folder name with a quote or a backslash still gives a file that can be parsed, with that name.
7. With `results = "out/evals"` already in `sonometer.toml`, `.gitignore` gains `out/evals/`.
8. When a file can't be written, it says which and why, and exits 2.
9. An unknown argument exits 2 and writes nothing.

## Security

- Given a path it would write to that is a symbolic link leading outside the folder, when `init` runs, then nothing outside is written, and it says so.

## Notes

- The wording of the `AGENTS.md` line is fixed on purpose. Some repositories test that file for certain words, and this line avoids them. Don't improve it.
- Every file is compared before any is written, so a run that is stopped halfway can be run again. One that is killed between making a file and filling it leaves an empty file, and the next run says what to do about it.
