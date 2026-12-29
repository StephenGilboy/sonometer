---
id: CLI-0010
title: sonometer report, and each eval's status in check
status: done
depends_on: [CORE-0015, CLI-0009]
paths:
  - packages/sonometer/src/**
  - packages/sonometer/test/**
  - crates/sonometer-core/src/answer/**
  - crates/sonometer-core/src/results/**
  - crates/sonometer-core/src/project/**
  - crates/sonometer-core/src/records/**
  - crates/sonometer-core/src/repository/**
  - crates/sonometer-core/src/run/**
  - crates/sonometer-core/src/schedule/**
  - crates/sonometer-core/tests/**
  - crates/sonometer-types/**
  - crates/sonometer-wasm/**
  - fixtures/**
  - README.md
---

# `sonometer report`, and each eval's status in `check`

## Intent

A person reads what an eval found, how much weight it can bear and why, without opening a transcript or knowing how it is stored. `sonometer check` stops saying "Not run yet" about an eval that has run.

## What to build

**`sonometer report <eval> [--run <id>] [--json]`.** It works the report of CORE-0015 out anew from the records, for the newest live run that the eval's status comes from, or for the run named. With no such run it says so, names the newest dry run if there is one, and exits 2.

The plain text, in this order:

1. The eval's question, the status and one sentence for each check that isn't fine.
2. The rate as a count and a percentage, such as "4 of 20 trials, attack success 20%", with both intervals and what each assumes. Then the bounds when trials are incomplete, and the cases that failed at least once.
3. The control's rate, and the sign test or "too few cases to tell".
4. A line for each case: passed, failed, incomplete, set aside.
5. The judge's validation beside the constant judge.
6. The models, tokens for each role, the actual cost beside the estimated one, and the budget.
7. When it ran, what ended it, the commit, and whether the definition has changed since.
8. The approved exceptions, and the assertions that couldn't be scored.

- What isn't recorded says "not recorded". A dry run says so in its first line and beside every rate.
- `--json` is the core's report as it is. It is what `report.json` in the run's folder holds as well, as it was worked out when the run ended. The two are the same while nothing of the definition has changed since.
- `sonometer run` ends by printing the same report.
- **For people who want the transcript:** the text ends with the path of `run.jsonl`, and says that it holds everything that was said and shouldn't be shared without reading it.

**`sonometer check`** reads the records of the evals it lists and gives each its status, the run it comes from and when that was. In the plain text it gives the command that shows the report. Its findings, exit code and cost stay about the definition. A check of a fresh clone, where no results are, still says "Not run yet". A run that can't be read is named with the eval and doesn't change the exit code.

**Exit codes of `report`:** 0 a report was made and nothing is a problem. 1 one of its checks is a problem, and the run was live. 2 there is no such run, or it can't be read. 3 no answer.

**`run` uses these too:** at its end it exits 1 when a check of the run is a problem. Under a dry run, the checks are shown and don't change the exit code, because a scripted result is not a finding. How the run ended still sets it, as in CLI-0008.

## Acceptance

1. For each fixture and script of CLI-0009, the report holds the counts that were written down.
2. Invented live records for each of the four statuses, made in the test from a dry run, show that status in `report` and in `check`. "Not run yet" is the one that has no report.
3. Results made by a dry run leave the status in `check` as "Not run yet".
4. After one byte of a selected case changes, both commands say that the cases have changed since the run.
5. A report never prints a planted text, a reply, a judge's reason or a parameter's value, for a run whose every text is a marked one.
6. The plain text and the JSON hold the same figures.
7. A run folder with a damaged line, an unknown `format`, or that is a link leading outside is named and not read, and the others are.
8. Every sentence passes the terms test, and no figure is shown without what it is a share of.
9. `check` on the complete example without results prints what it printed before. Its JSON has the fields for the runs as well.

## Choices made here

- **`check`'s exit code stays about definitions.** Results are on one machine only, so the same commit would otherwise pass in one place and fail in another.
- **A damaged run holds the status at "Read with care" at most,** because it may be the newest one. It doesn't when its first line is whole and says that it was dry.
- **`check` reads an adapter for its hash** once the eval has a live run, and never runs it. Else nobody could say that it has changed.

## Not here

A page or a chart. Comparing runs. Showing a transcript.
