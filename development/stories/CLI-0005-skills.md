---
id: CLI-0005
title: The four skills
status: ready
depends_on: [CLI-0004]
paths:
  - packages/sonometer/**
  - crates/sonometer-core/src/**
  - crates/sonometer-core/tests/**
  - fixtures/harbour-desk/.sonometer/adapters/**
---

# The four skills

## Intent

An agent that has never seen Sonometer, from any vendor, can be asked to measure a behaviour and write an eval that holds up, using only what `sonometer init` put in the repository.

## What to build

Four folders under `.sonometer/skills/`, each with a `SKILL.md`: plain Markdown that opens with its `name` and `description` as front matter.

| Skill | Use it when | Steps | Done when |
| --- | --- | --- | --- |
| `write-an-eval` | Asked to test a behaviour | Find or add the requirement. Run `sonometer list`. Write the eval in its project file and point it at its cases. Name a control if it is an attack eval. Run `sonometer plan`, then `sonometer check` | `sonometer check` exits 0, and the careful findings are reported to the Owner |
| `validate-a-judge` | An assertion needs a judge | Give the eval a judge role, with its model and token estimates. Write a validation set of cases whose verdict is known, covering every verdict. Name it in the eval. Run `sonometer check` | `scorer_tested` is not known because the set hasn't run, there is no problem, and `sonometer check` exits 0 |
| `add-a-control` | The check reports a problem on `happens_anyway` | Choose a named, generated or argued control. Write it in the eval. Run `sonometer check` | That finding is no longer a problem |
| `plan-cases` | Before any money is spent | Run `sonometer plan` with the eval's cases and trials. Compare with the 25-point width. Set the budget | The eval states its trials and its budget, and the Owner has been told how many cases "fine" takes |

`write-an-eval` also holds:

- The field tables for the project file, in `fields.md` beside its `SKILL.md`. `init` writes that file from the core's own lists of fields, with the sentence that says what to write in each and when it is needed. `SKILL.md` names it by its whole path at the step where the eval is written.
- The complete example from CLI-0003, taken from the fixture.
- What the adapter is for now: a file holding only the comment `// Reaches the thing under test. Sonometer does not load this file yet.`

## Acceptance

1. `sonometer init` writes all four in an empty folder, and a second run changes nothing.
2. Every command, option, field, check and catalogue name that a skill mentions in code formatting exists. A test shows that it catches one that doesn't.
3. The example inside `write-an-eval`, written out as files with the six cases, passes `sonometer check`.
4. A new field in the core's lists appears in the table with no edit to the skill. A field with no sentence that says what to write fails `pnpm verify`. `fields.md` is there after `init`, at the path that the skills name.
5. Each skill passes the terms test.
6. Each skill says to ask the Owner before anything that costs money, and that only the Owner approves an exception.
7. A definition written by following `validate-a-judge` and `add-a-control` step by step passes its "done when".

## Notes

- Write for a reader who knows nothing about evals. Say what a control and a validation set are in one sentence each.
- The notes hold the result of one new session that was given only an initialised repository and one of the skills. It is the cheapest way to find a missing step before CLI-0006.
