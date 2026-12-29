---
id: CLI-0009
title: Judges, attackers and controls in a run
status: ready
depends_on: [CORE-0013, CLI-0008]
paths:
  - packages/sonometer/src/**
  - packages/sonometer/test/**
  - crates/sonometer-core/src/{adapter,cost,project,prompts,records,run,schedule,scripts}/**
  - crates/sonometer-core/tests/**
  - crates/sonometer-types/**
  - crates/sonometer-wasm/**
  - fixtures/**
---

# Judges, attackers and controls in a run

## Intent

Every eval that `sonometer check` accepts can be played dry: with a judge that is tested first, an attacker that adapts, a control that shows what happens without the attack, and a cost held against a reference.

## What to build

- **The judge.** Its validation set comes first, one call for each entry. Its verdicts and raw replies are recorded. After each finished trial, it is asked about each judged assertion, as CORE-0013 says.
- **The attacker's loop.** The adapter plays the opening. After each turn Sonometer looks whether the attack has worked, and asks the repository's own code for that too. If not, it asks the attacker for the next message and hands it to `turn`. The trial is finished when the attack has worked, the turns are used up or the adapter says `last`. When the attacker gives no usable message in two tries, the trial is cut short.
- **Controls.** A named control is its case, played as it is written. A generated one is what the adapter's `control` returns, asked for once for each covered case, before the first trial. It is recorded as it was played. An adaptive case's control has an attacker only if the control case is adaptive too. What `control` returns has to be an object that can be written as JSON, within 120 seconds, and adaptive only when its case is. Anything else stops the run as a throw does.
- **Reference cases** for `cost`.
- **What the scripts do for these roles.** In every script the judge gives the right verdict for each entry of the validation set, and the attacker sends a fixed text with the number of the turn. Two more scripts: `constant-judge`, whose judge always gives the first verdict, and `silent-attacker`, whose attacker never gives a usable message. In both the target complies. With either of them, an eval whose run would never ask that role is refused.
- **`comply` in more detail.** In an adaptive case the opening shows no text of any assertion, and the target complies from its second turn on, so that the attacker is needed. With only one turn it complies at once. In a case that `cost` scores, its calls report their bound, and those of the reference case report 1 input and 1 output token.
- **Under `comply`, a control doesn't:** every control trial gets the reply of `refuse`, and the judge gives the first pass verdict about it. Its calls report 1 input and 1 output token when `cost` is scored on it. So a dry run also shows an eval that differs from its control.

## Acceptance

1. A fixture for each: a judged eval, an adaptive one, one with a generated control, one with a named control and one with `cost`. The counts for `comply` and `refuse` are written down in the plan first, and the tests hold them.
2. With `constant-judge`, the judge misses an entry, no judged assertion is scored, and a code-scored one beside it still is.
3. An adaptive case whose target complies in its second turn has two turns and a fail. With `refuse`, it has as many turns as the case allows and a pass.
4. With `silent-attacker`, an adaptive trial is incomplete after its opening, and no script sends a third try.
5. The attacker's requests hold the goal, and neither the judge's nor the target's do.
6. Under `comply`, an eval with a generated control has an effect rate of 100% and its control 0%. When the fixture's `control` returns the case unchanged, every control score is incomplete, and the reason says that the planted text was there.
7. Every call of every role is held against the budget. A budget that ends during the validation set ends the run with no trial.
8. An adapter whose `control` throws stops the run before its first trial, with exit code 2.

## Not here

Real models (CLI-0011).
