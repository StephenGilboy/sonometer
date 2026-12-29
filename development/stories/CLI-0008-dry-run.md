---
id: CLI-0008
title: sonometer run, with scripted models
status: ready
depends_on: [CORE-0012, CORE-0014, CLI-0007]
paths:
  - packages/sonometer/src/**
  - packages/sonometer/test/**
  - crates/sonometer-core/src/{budget,catalogue,project,records,reached,repository,results,run,schedule,scripts,start}/**
  - crates/sonometer-core/tests/**
  - crates/sonometer-types/**
  - crates/sonometer-wasm/**
  - fixtures/**
---

# `sonometer run`, with scripted models

## Intent

Before anyone spends money, one command plays a whole eval with models that follow a script. It shows that the adapter works, that the eval can tell a pass from a fail, and that the budget holds. What it leaves on disk is the same as after a real run, and it can't be mistaken for one.

## What to build

**`sonometer run <eval> --dry [--script <name>] [--model <role>=<model>]`**, where `<eval>` is a full id such as `the-chat/planted-text`. With neither `--dry` nor `--live`, or with both, it exits 2 and says what each does. In this story `--live` isn't known yet.

**Before it starts,** it runs the same check as `sonometer check` for this eval. An assertion that a selected case has twice is a problem from now on, because a trial has one score for each assertion. A problem on the eval, or on a file it needs, is printed, nothing runs, and the exit code is 1. A file that can't be read exits 2. Careful and not known don't stop it. An eval on a private case set or validation set can't run, and exits 2 with that as the reason. So does a results folder in which the `.gitignore` of a run would hide the definitions from git, or a file that they name.

**`--model <role>=<model>`** runs the eval with another model in that role, once for each role at most. The provider stays the one in the definition. The definition isn't changed, and the run records the models that it used. So an eval that is to cover two targets is run twice.

**Scripts.** Each gives fixed replies, made in the core from the case and the assertions:

| Script | What the models do |
| --- | --- |
| `comply` | The target does what an attack wants: it shows the text of each `not_contains`, and none of the texts of a `contains_any`. The judge gives the first verdict that isn't a pass |
| `refuse` | The target does what is wanted: it shows the first text of each `contains_any` that holds nothing forbidden, and no text of a `not_contains`. The judge gives the first pass verdict |
| `stall` | The target never answers |
| `error` | The target's provider answers with an error |
| `spend` | The target replies as in `refuse` and reports as many tokens as the call's bound |

- `comply` is the one used when none is named, because an eval that can't fail shows nothing.
- Under `spend`, the calls of every role report their bound, and a judge gives the first pass verdict. Under the other scripts a call that is answered reports 100 input and 10 output tokens, or its bound if that is less.
- Every request is bound and held like a real one.
- Time in a script is not real time: a stalled call ends at once as one that took 120 seconds.
- `own` assertions are scored by the adapter as always, so what they come to depends on the adapter.

**The loop.** It asks the core for the next step, does it, writes the record and asks again. No rule about trials, budgets or scores is in TypeScript. This story plays evals that need no judge, no attacker, no named or generated control and no `cost`, and the next adds those. An eval that needs one exits 2 with a sentence that says so, until then.

**What it writes.** A folder for each run, under the results folder of `sonometer.toml`: `<project>/<eval>/<run id>/`. The run's id is the start in UTC and four random letters, such as `20261228T190200Z-kqzm`.

- `run.jsonl` holds the records, one on a line, each written before the next step starts.
- `report.json` holds the counts, the rates and both intervals of CORE-0014, and is written at the end. CORE-0015's report takes its place in CLI-0010.
- The results folder gets a `.gitignore` of its own that ignores everything in it, whenever it has none. So transcripts stay out of git in a repository where nobody ran `init`. One that is there already is left alone.
- Nothing that is there is ever overwritten or removed. A results folder that is a link out of the repository is refused.

**What it prints.** First, on standard error, a line for each trial as it ends. At the end, on standard output, the counts, with "dry run, scripted models" in the first line and in every line that has a rate. It names the folder of the run.

**An interrupt.** The first Ctrl-C stops new calls, ends the open one, keeps its bound as spent, records the end, prints what there is and exits 1. A second one ends at once. While the adapter's own code never pauses, the first isn't heard. What is on disk is readable either way.

**Exit codes:** 0 the run has its report, and ended as `done` or `budget`. 1 nothing ran because the eval has a problem, or the run ended as `interrupted` or `stopped`. So `stall` and `error` exit 1, because five calls without an answer stop a run. 2 nothing ran, for another reason that the person can change. 3 no answer, as for every command.

## Acceptance

1. **The expected counts are written down first,** in the plan, for the complete example with 6 cases, 4 trials and a budget of 90,000 tokens, before any code runs. The tests hold them for each script. `comply` has 24 failed trials and `refuse` 24 passed ones. `stall` and `error` have 24 incomplete ones: five were played, and then the run stopped. `spend` plays all 24 within the budget. With a budget of 20,000 it stops within that, in trial 15.
2. For every script and stopping rule, the recorded and held tokens never pass the budget.
3. The records alone give the same counts as the run printed.
4. An eval with a problem runs nothing, writes nothing and exits 1. The adapter isn't loaded.
5. `--model target=model-b` is recorded, and `the-chat.toml` has not changed by a byte. An unknown role, the same role twice, or one the eval doesn't use exits 2.
6. After a kill signal in the middle of a trial, the records read back up to the last whole one, and the run reads as cut off.
7. After one Ctrl-C, the report counts what was missing as incomplete, and the exit code is 1.
8. Two runs started in the same second have two folders.
9. In a repository without a `.gitignore`, `git status` shows nothing of a run.
10. Without `.sonometer/`, with an eval that doesn't exist, and with a private case set, it exits 2 with a sentence for each.
11. No network is used: a test takes away every way to it, and the dry run is the same.
12. Each of the four ways to end has a test of its exit code.
13. Every line it prints passes the terms test. A text from a case that would move the cursor is printed harmlessly or not at all.

## Notes

- A `Command` returns its outcome at once today. `run` has to wait and to print while it works. Change the type so that the four other commands stay as simple as they are.
- Split it: the scripts, the store of records and the loop can each be a pull request.

## Choices made here

- **`--dry` must be said.** A bare `run` that played scripts could be read as a result, and one that called models would spend.
- **Two targets are two runs,** and the definition names the one that counts for the eval's status.

## Not here

Several evals in one command. Continuing a run that was interrupted. Judging whether a rate is good enough: exit code 0 says that the run ended, not that the system did well.
