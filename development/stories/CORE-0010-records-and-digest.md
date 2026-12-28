---
id: CORE-0010
title: The records of a run and their digest
status: ready
depends_on: [CORE-0008, CORE-0009]
paths:
  - crates/sonometer-core/src/records/**
  - crates/sonometer-core/tests/records*
  - crates/sonometer-types/**
  - Cargo.toml
  - crates/sonometer-core/Cargo.toml
---

# The records of a run and their digest

## Intent

Months later, a person can open a run and see what was asked, of which model, with which definition, and what came back. What wasn't recorded says so, and a result made from an older definition can't pass for a new one.

## What to build

The records as Rust types, with the generated JSON Schema and TypeScript types, and functions that read them back from JSON text. Whatever may be missing is `not recorded`, never zero, blank or left out.

| Record | Holds |
| --- | --- |
| Run | `format` (1), its id, the eval's full id, the configuration, the script or `live`, when it started, the metric, the stopping rule and its numbers, the budget, the digest, and the ids of the cases and the controls that the run is about |
| Trial | Its number, its case, whether it is the eval's, a control's or a reference case's, its status and what ended it, its turns, and whether what is tested reached the target |
| Call | Its trial or validation entry, its role, the model asked, the model that answered, the request, the reply, the tokens reported, the tokens held against the budget, and what went wrong |
| Score | Its trial, the case it was scored for, its assertion, pass, fail or incomplete, its scorer and the reason |
| Judge validation | Its entry's id, assertion, right verdict, the judge's verdict and whether they agree |
| End | When it ended and why: `done`, `budget`, `interrupted`, `stopped` with the reason |

- **The configuration** is the provider and model of each role, the parameters, and the commit of the repository with whether anything was uncommitted. Outside git, the commit is not recorded.
- **A trial's status** is `finished`, `incomplete` or `set aside`. Only `until_reached` sets trials aside (CORE-0012).
- **A run is one event after another,** each record written once and never changed. So whatever was written before a crash can still be read. A run with no End was cut off, and says so.
- **Text that isn't whole.** A last record that was cut while it was written is ignored, and the answer says that one was. A damaged record anywhere else makes the run one that can't be read, with the place named. A `format` that this version doesn't know does the same.

**The digest** says what a result was made from. It has one SHA-256 for each part, so that the answer can name what changed:

| Part | Covers |
| --- | --- |
| `eval` | The eval's table without `name`, `requirements`, `budget`, and each role's `model`, `provider` and token estimates |
| `cases` | Every case the run is about, whole: selected cases, control cases and reference cases |
| `validation set` | The entries, when a judge scores a selected assertion |
| `adapter` | The adapter's file and each file it lists (CLI-0007), by path and content |
| `prompts` | Sonometer's own prompts for the roles that are used (CORE-0013) |

Two definitions that mean the same have the same digest: comments, spacing, the order of keys and `4` for `4.0` don't matter. The order of cases does, because trials follow it. Every part is taken when the run starts, from the same bytes that the run uses.

Given a run and the definition as it is now, a function says that they are the same, or names the parts that differ. A part that can't be read now is not known, not the same.

## Acceptance

1. Each record written and read back is the same, with every optional value missing and with every one present.
2. A record with a missing value and one with zero read back as different things.
3. A text cut inside its last record gives every record before it and says that one was cut. Cut anywhere else, or with an unknown `format`, it isn't read, and the sentence names the line.
4. A run with no End reads as cut off.
5. Changing a comment, the spacing, the eval's name, its budget or a role's model leaves the digest alone. Changing the question of an assertion, a selected case, a control case, one entry of the validation set, one byte of a listed file or a prompt changes exactly the part it belongs to.
6. Changing a case that the run isn't about changes nothing.
7. The digest of the complete example is written into a test as a literal, so that a change to how it is made can't go unnoticed.
8. No record has a field for an account, an address, a token or a path outside the repository.

## Notes

- Later steps upload and read these same records. That is why `format` is in the run.
- A listed file's content is hashed as bytes, and TypeScript hands it over. If hashing in the core would mean sending large files across, the plan may hash in TypeScript instead and say so. What each part covers stays in the core.

## Choices made here

- **Runs are never pooled.** Every figure is about one run, so results from two configurations can't be mixed.
- **A model is in the configuration, not in the digest,** because choosing another model gives another run and not an older definition.

## Not here

Where the files are kept (CLI-0008). A private store. Results that other tools made.
