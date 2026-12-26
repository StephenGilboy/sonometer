---
id: CLI-0001
title: sonometer plan
status: ready
depends_on: [CORE-0001]
paths:
  - crates/sonometer-core/src/plan/**
  - crates/sonometer-wasm/**
  - packages/sonometer/**
  - scripts/**
  - package.json
---

# `sonometer plan`

## Intent

Before writing an eval or spending money, a person asks "if I run this many cases this many times, how much will I know?" or "how many cases do I need?", and gets an answer they can use without knowing statistics.

## What to build

Two forms. Both work in any folder, with no `.sonometer/`.

**`sonometer plan --cases <n> --trials <n> [--rate <0 to 1>] [--json]`** gives both confidence intervals. `--trials` is trials for each case. `--rate` is the eval's metric, and without it the rate is 0, which means zero failures.

**`sonometer plan --width <points> [--json]`** gives the cases needed for a cases interval that narrow at zero failures. It isn't combined with the other three.

Plain text says which result it assumes, gives both intervals as percentages to one decimal place, and explains in one line each:

- what a confidence interval is
- that the trials interval is right if repeated trials of a case are independent, and the cases interval if they always agree, so the right width is usually between the two
- that neither covers cases unlike the ones tested

JSON is one object: `format`, `cases`, `trials`, `rate`, `trials_interval` and `cases_interval`, or `format`, `width` and `cases_needed`. An interval has `lower` and `upper`, from 0 to 1, unrounded. `format` is 1. `trials` is trials for each case.

Exit 0 with an answer. A missing, invalid, repeated or unknown argument exits 2, with one plain sentence on standard error and nothing on standard output, with or without `--json`.

This is also the first command with types worth sharing, so it sets up how the JSON Schema and TypeScript types are made from the Rust types. See `development/decisions/types-are-generated-when-built.md`.

## Acceptance

1. `--cases 5 --trials 4 --rate 0.2` prints 5.7% to 43.7% and 0.5% to 71.6%.
2. `--cases 6 --trials 4` prints 0% to 14.2% and 0% to 45.9%, and says it assumes zero failures.
3. `--width 25` prints 13.
4. For each of those, the JSON has exactly the fields named, and its numbers come from the core.
5. Each of these exits 2 with its own sentence: no arguments, `--cases` without `--trials`, `--cases 0`, `--trials 1.5`, `--rate 1.2`, `--rate 20%`, `--width 0`, `--width 25 --cases 5`, `--cases 5 --cases 6`, `--colour`.
6. The TypeScript types and the JSON Schema for these answers are generated from the Rust types. Renaming a field in Rust makes `pnpm verify` fail until the TypeScript follows.
7. No rule or figure is worked out in TypeScript. It turns arguments into data and the answer into text.
8. Every sentence passes the terms test.

## Notes

- Whether an argument is a number is for TypeScript to settle. Whether that number makes sense is for the core.
- The core's upper bound for 0 of 24 is 14.25%, so one decimal place could read 14.2% or 14.3%. Pick the formatting once, test it, and use it for every percentage.
