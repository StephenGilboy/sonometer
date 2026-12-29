---
id: CORE-0010
title: The records of a run and their digest
status: done
depends_on: [CORE-0008, CORE-0009]
paths:
  - crates/sonometer-core/src/records/**
  - crates/sonometer-core/src/scoring/mod.rs
  - crates/sonometer-core/src/repository/**
  - crates/sonometer-core/src/cases/**
  - crates/sonometer-core/src/project/**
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
| Run | `format` (1), its id, the eval's full id, the configuration, the script or `live`, when it started, the metric, the stopping rule and its numbers, the budget, the digest, the paths that the adapter lists, the approved exceptions of the eval, and what the run is about. For each case: its id, whether it is selected, a reference case or both, and its selected assertions with their scorers, and for a `cost` its reference case. For each control: its kind, its case if it is named, and the selected cases it covers. The entries of the validation set that the judge will be asked about |
| Trial | Its number, its case, whether it is the eval's, a control's or a reference case's, its status and what ended it, its turns, and for each case that it is scored for, the text that had to reach the target or stay out of it, and whether it did |
| Call | Its trial and turn, the trial that a judge scores, or its validation entry. Its role, the model asked, the model that answered, the request, the reply, the tokens reported, the tokens held against the budget, whether it was answered, not answered or not taken, and what went wrong |
| Score | Its trial, the case it was scored for, its assertion, pass, fail or incomplete, its scorer and the reason |
| Judge validation | Its entry, by its number in the run, the right verdict, the judge's verdict and whether they agree |
| End | When it ended and why: `done`, `budget`, `interrupted`, `stopped` with the reason |

- **The configuration** is the provider and model of each role, the parameters, and the commit of the repository with whether anything was uncommitted. Outside git, the commit is not recorded.
- **A trial's status** is `finished`, `incomplete` or `set aside`. Only `until_reached` sets trials aside.
- **A run is one event after another,** each record written once and never changed. So whatever was written before a crash can still be read. A run with no End was cut off, and says so.
- **Trials, turns, controls and entries are counted from 1.** A trial of a selected reference case is the eval's. Times are in UTC, such as `2026-12-28T19:02:00Z`.
- **Text that isn't whole.** A last record that was cut while it was written is ignored, and the answer says that one was. A damaged record anywhere else makes the run one that can't be read, with the place named. A `format` that this version doesn't know does the same, and so does a record that doesn't fit the ones before it: a trial out of number or of a case that the run doesn't have, a score that its trial doesn't get or gets twice, a score or an open trial that is missing when the run has an end, or anything after the end.

**When a case has had enough trials,** and what counts as missing when the run ends early:

| Rule | A case has had enough | The budget is spent |
| --- | --- | --- |
| `fixed` | After `trials_per_case` trials | The trials it still lacks are missing |
| `budget` | After `trials_per_case` trials | Nothing is missing. The trial that was open is incomplete |
| `first_success` | After its first trial that fails, or `trials_per_case` | A case that hasn't failed is missing the trials it still lacks |
| `until_reached` | After `reached_trials` trials that reached the target, or `reached_trials` plus `spare_trials` in all | The counted trials it still lacks are missing |

- After any other end than `done` and `budget`, and in a run with no End, what a case lacks is missing under every rule.
- Under `until_reached`, one of the eval's own trials in which the text never reached the target is set aside, whatever ended it, one with no call included. It has no score. A control's trial is never set aside. One that reached and was then cut short is counted, as incomplete. A case that uses up its spare trials is missing the counted ones it still lacks.
- A control needs `trials_per_case` trials, or `reached_trials` under `until_reached`. Under `first_success` it needs no more once it has failed for each case it covers, whatever those cases did (CORE-0012). Under `budget`, a spent budget leaves a control with nothing missing either.
- A case that never had a trial under `budget` is shown as not played. It has no incomplete trial.
- **A missing trial has no record and counts as incomplete everywhere,** but for a case for which nothing could be scored: CORE-0014 counts it there among the trials with no outcome. One function here gives, from the records alone, how many each case and each control is missing. CORE-0012 and CORE-0014 use it, and nothing else counts them.

**The digest** says what a result was made from. It has one SHA-256 for each part, so that the answer can name what changed:

| Part | Covers |
| --- | --- |
| `eval` | The eval's table without `name`, `requirements`, `budget`, and each role's `model`, `provider` and token estimates |
| `cases` | Every case the run is about, whole: selected cases, control cases and reference cases |
| `validation set` | The entries, when a judge scores a selected assertion |
| `adapter` | The adapter's file and each file it lists (CLI-0007), by path and content |
| `prompts` | Sonometer's own prompts for the roles that are used (CORE-0013) |

The digest is of what is written. Comments, spacing, the order of keys and `4` for `4.0` don't matter. The order of cases does, because trials follow it. A field that is left out and one written with its usual value are different, because the usual value may change with a version. Every part is taken when the run starts, from the same bytes that the run uses.

Given a run and the definition as it is now, a function says that they are the same, or names the parts that differ. A part that can't be read now is not known, not the same.

`check` and `report` never load the adapter. They hash its file and the paths that the run recorded, as they are now. A new list is a change to the adapter's file. A list that the adapter works out while it loads could change unseen, so the contract asks for one that is written out.

## Acceptance

1. Each record written and read back is the same, with every optional value missing and with every one present.
2. A record with a missing value and one with zero read back as different things.
3. A text cut inside its last record gives every record before it and says that one was cut. Cut anywhere else, or with an unknown `format`, it isn't read, and the sentence names the line. A first record that was cut leaves nothing to read.
4. A run with no End reads as cut off.
5. Changing a comment, the spacing, the eval's name, its budget or a role's model leaves the digest alone. Changing the question of an assertion, a selected case, a control case, one entry of the validation set, one byte of a listed file or a prompt changes exactly the part it belongs to.
6. Changing a case that the run isn't about changes nothing.
7. The digest of the complete example is written into a test as a literal, so that a change to how it is made can't go unnoticed.
8. After a run, one byte changed in a file that the adapter listed changes the `adapter` part, with the adapter never loaded. A listed file that is gone makes that part not known.
9. For each rule and each way to end, and for a run with no End, a test gives the missing trials of a case and of its control. Under `until_reached` with 3 to reach and 2 spare, a case that reached once in five trials has four set aside and two missing. With a named control that covers two cases, and a run that ended before the second case was played, the control's missing trials and both cases' come out right after the project file has changed.
10. No record has a field for an account, an address, a token or a path outside the repository.

## Notes

- Later steps upload and read these same records. That is why `format` is in the run.
- A listed file's content is hashed as bytes, and TypeScript hands it over. If hashing in the core would mean sending large files across, the plan may hash in TypeScript instead and say so. What each part covers stays in the core.

## Choices made here

- **Runs are never pooled.** Every figure is about one run, so results from two configurations can't be mixed.
- **A model is in the configuration, not in the digest,** because choosing another model gives another run and not an older definition.

## Not here

Where the files are kept (CLI-0008). A private store. Results that other tools made.
