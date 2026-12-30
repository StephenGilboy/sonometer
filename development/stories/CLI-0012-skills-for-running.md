---
id: CLI-0012
title: The skills and the documents for running
status: ready
depends_on: [CLI-0011, CLI-0013]
paths:
  - packages/sonometer/skills/**
  - packages/sonometer/test/**
  - packages/sonometer/src/commands/init.ts
  - crates/sonometer-core/src/start/**
  - crates/sonometer-core/src/run/**
  - crates/sonometer-core/tests/**
  - crates/sonometer-types/src/adapter.d.ts
  - scripts/**
  - fixtures/**
  - development/comparison.md
  - README.md
---

# The skills and the documents for running

## Intent

An agent that has only the installed package can write an adapter, play the eval dry, and hand the Owner a live run to say yes to. It never starts one itself, and it doesn't take a dry run for a result.

## What to build

**A fifth skill, `run-an-eval`:** write the adapter from the contract of CLI-0007 with one whole example; run it dry with `refuse` and `comply` and see that the eval passes one and fails the other; read the report; set a budget with room above the estimate for the bound of the last call; have the Owner start the live run, with the command to type; and say what the result does and doesn't show, starting from its status. It says plainly:

- A dry run says that the eval works. It says nothing about the model.
- An agent never starts a live run, never types the answer for the Owner and never asks for their token.
- Transcripts in the results folder may hold private text and are never committed. A report may be.

**The other four** no longer say that Sonometer doesn't run evals or doesn't load the adapter. `write-an-eval` gives the first lines of a real adapter. `validate-a-judge` says how the set is run and what to do when the judge misses an entry. `add-a-control` says what a control's result means and that a control case goes in `select.exclude`. It puts `generated` first, because one named control for many cases can hardly ever show more than "careful" (CORE-0014). `plan-cases` says what the cost includes now.

**`sonometer init`** still writes the skills as they are. Its texts and `README.md` say what the six commands do, which of them can spend, and what has to be true before it does.

**The test that holds the skills to the program** covers the new skill and the adapter's contract: its example loads and plays.

## Acceptance

1. The example adapter in `run-an-eval`, copied into the cold-agent kit's repository with the complete example's eval, plays dry with both scripts and gives the counts that the skill states.
2. No skill, starter file or page says that evals can't be run.
3. A repository set up with the last version keeps its own copies of the skills, and `init` says which differ.
4. Every command, flag, script name and field that a skill names exists, by the test of CLI-0005.
5. The packed file holds the fifth skill and the types of the adapter, and in a repository without the workspace `run --dry` and `report` work.
6. Every text passes the terms test.

## Not here

A second cold-agent test. It would use Stephen's model allowance, so the orchestrator asks him if it seems worth it.
