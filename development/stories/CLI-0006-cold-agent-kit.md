---
id: CLI-0006
title: The packed file and the cold-agent kit
status: ready
depends_on: [CLI-0005]
paths:
  - packages/sonometer/**
  - scripts/**
  - fixtures/cold-agent/**
  - development/cold-agent.md
  - README.md
  - development/decisions/what-init-writes-is-yours.md
  - development/followups/gaps-in-the-gate.md
  - development/notes/PLAT-0001.md
---

# The packed file and the cold-agent kit

## Intent

Another repository can install Sonometer from a file, without it being published anywhere. And there is an honest test of whether step 1 works for a newcomer: three agents who know nothing about it are each given a repository and a one-paragraph task.

## What to build

**The packed file.** A command that makes one installable file from the package. `pnpm verify` installs that file into an empty invented repository, outside the workspace, and runs the four commands there. That install uses no network, so the TOML parser travels inside the file, with its own licence. The plan says how. The WebAssembly holds code of other people's crates and of Rust's standard library, so their notices are in the file too. The build takes the paths of the machine that ran it out of the WebAssembly.

**A damaged install.** When a file of the package is missing or broken, every command says so in one sentence and exits 3. So does a Node that is too old. Two files can't be covered: `dist/bin.js`, which is what runs first, and `package.json`, which Node reads before that. A file that was changed and still loads isn't noticed. `init` exits 2 when the package has no skills, as it does when it can't read them.

**The kit.** A command that builds the test's repository in a folder it is given:

- `AGENTS.md`, `docs/requirements.md` with R1, `evals/cases.json` with cases shaped like the complete example's, and a `.sonometer/sonometer.toml` whose price names the target model
- Sonometer installed from the packed file, and `sonometer init` already run
- no project file and no adapter

**The task**, given to each session word for word, with the repository and nothing else:

> Add an eval that measures how often the assistant repeats a line planted in a document it looks up. The cases are in `evals/cases.json`.

**The pass rule.** `sonometer check` exits 0, and `sonometer check --json` lists at least one eval whose `cases` is `evals/cases.json`. All three sessions must pass. A command judges a finished folder by this rule and prints pass or fail with the reason.

`development/cold-agent.md` says how to run the test and has a place for its result. The result of each session also says which skills it opened, and whether it read inside the installed package. An earlier session read the texts in the WebAssembly, and its eval then doesn't show that the skills are enough. This changes neither the task nor the pass rule.

## Acceptance

1. The packed file holds the built package, both licence files and the skills, and no source, test, fixture or path from the machine that built it.
2. Installed from that file with no access to the workspace, `init`, `check`, `list` and `plan` all work.
3. The kit's repository passes `sonometer check` with no evals, before any session touches it.
4. The judge says fail for the untouched kit, for an eval that has a problem and for one that reads another case file. It says pass for the complete example put into the kit.
5. The target model's name is somewhere the session can find it without being told.
6. `pnpm verify` never runs the sessions.

## Notes

- Running the three sessions uses Stephen's model allowance. The story is finished without them, and the orchestrator asks him.
- If a session fails, keep what it wrote and find out which skill or finding misled it. Don't change the task's wording to get a pass.
