---
id: CLI-0001
title: sonometer plan
status: ready
depends_on: [CORE-0001, CORE-0002]
paths:
  - crates/sonometer-core/src/plan/**
  - crates/sonometer-core/src/statistics/**
  - crates/sonometer-core/tests/plan*
  - crates/sonometer-core/Cargo.toml
  - crates/sonometer-types/**
  - crates/sonometer-wasm/**
  - packages/sonometer/**
  - scripts/**
  - package.json
  - Cargo.toml
  - .gitignore
---

# `sonometer plan`

## Intent

Before writing an eval or spending money, a person asks "if I run this many cases this many times, how much will I know?" or "how many cases do I need?", and gets an answer they can use without knowing statistics.

## What to build

Two forms. Both work in any folder, with no `.sonometer/`.

**`sonometer plan --cases <n> --trials <n> [--rate <0 to 1>] [--json]`** gives both confidence intervals. `--trials` is trials for each case. `--rate` is any rate the person expects, such as a pass rate or an attack success rate, and the intervals are for that same rate. Without it, the intervals are for the share of trials that fail, when none do.

**`sonometer plan --width <points> [--json]`** gives the cases needed for a cases interval that narrow at zero failures. It isn't combined with the other three.

Plain text opens by saying what the figures are for. With `--rate 0.2`: "If the rate comes out at 20%:". Without it: "If no trial fails, the true share of trials that fail could still be:". It gives both intervals as percentages, and explains in one line each:

- what a confidence interval is
- that the trials interval is right if repeated trials of a case are independent, and the cases interval if they always agree, so the right width is usually between the two
- that neither covers cases unlike the ones tested

JSON is one object: `format`, `cases`, `trials`, `rate`, `trials_interval` and `cases_interval`, or `format`, `width` and `cases_needed`. An interval has `lower` and `upper`, from 0 to 1, unrounded. `format` is 1. `trials` is trials for each case. Without `--rate`, `rate` is 0.

Exit 0 with an answer. A missing, invalid, repeated or unknown argument exits 2, with one plain sentence on standard error and nothing on standard output, with or without `--json`.

This is also the first command with types worth sharing, so it sets up how the JSON Schema and TypeScript types are made from the Rust types. See `development/decisions/types-are-generated-when-built.md`.

## Acceptance

1. `--cases 5 --trials 4 --rate 0.2` prints 5.7% to 43.7% and 0.5% to 71.6%, and never says that the rate is a failure or a success.
2. `--cases 6 --trials 4` prints 0% to 14.2% and 0% to 45.9%, and says these are for the share of trials that fail, when none do.
3. `--width 25` prints 13.
4. For each of those, the JSON has exactly the fields named, and its numbers come from the core.
5. Each of these exits 2 with its own sentence: no arguments, `--cases` without `--trials`, `--cases 0`, `--trials 1.5`, `--rate 1.2`, `--rate 20%`, `--width 0`, `--width 25 --cases 5`, `--cases 5 --cases 6`, `--colour`.
6. The TypeScript types and the JSON Schema for these answers are generated from the Rust types. Renaming a field in Rust makes `pnpm verify` fail until the TypeScript follows.
7. No rule or figure is worked out in TypeScript. It turns arguments into data and the answer into text.
8. Every sentence passes the terms test.

## Notes

- `--cases=5` means the same as `--cases 5`.
- Whether an argument is a number is for TypeScript to settle. Whether that number makes sense is for the core.
- A bound of exactly 0 or 1 prints as `0%` or `100%`. Every other one has one decimal place, rounded once from the core's figure. The rate prints as a percentage with no zeros at the end, so 0.2 is `20%`, 0.125 is `12.5%`, 0.07 is `7%` and 0.57 is `57%`. The upper bound for 0 of 24 is 14.247%, so it prints 14.2%.
