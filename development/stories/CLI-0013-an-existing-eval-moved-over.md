---
id: CLI-0013
title: An existing eval, moved over and compared
status: done
depends_on: [CLI-0010]
paths:
  - packages/sonometer/**
  - crates/**
  - fixtures/**
  - development/comparison.md
---

# An existing eval, moved over and compared

## Intent

A repository that already runs an eval with a harness of its own gets the same answers from Sonometer. If it doesn't, each difference is known and explained before anybody trusts either one with money.

## What to build

**In that other repository,** as pull requests there that Stephen merges: its `.sonometer/`, an adapter with a test, and a command that plays one attack eval both ways. The command is run by hand with a packed Sonometer, because Sonometer isn't published and nothing there can install it. Its own harness stays as it is and keeps running. The eval is one whose assertions are all scored by code, with cases of one turn, of several turns and at least one that is adaptive.

**The comparison** is dry and uses no network. Both sides get the same scripted replies and the same number of trials, for each target that the eval covers and for each of the five ways a target can behave: comply, refuse, stall, error and use up the budget. Each case is compared by its worst trial: failed, passed or incomplete.

**What an adapter has to be able to say.** The survey found two gaps, and they are closed here first:

- `ask` takes `tool_choice` with the value `required`, `reasoning_effort` and `chat_template_kwargs`, and `start` is told the target's `model`.
- Where an adapter offers tools, a script that answers asks for one first, once in each turn. The adapter's `looks_up` names the one for a case.

**In this repository:** `development/comparison.md`, with how the comparison is made, what was equal, and each difference with its reason, without naming the other repository or copying from it. And whatever fault in Sonometer the comparison finds, corrected here with a test on invented data.

**A difference is allowed** only when it follows from a rule that a story here states on purpose. The two that are expected: when the budget runs out, Sonometer goes round by round, so other cases have been played than when they are played one after another. And its bound for a call may differ, so it may stop at another call.

## Acceptance

1. For comply, refuse, stall and error, every case has the same worst trial on both sides, for each target. Under `comply` every case fails on both, and under `refuse` every case passes. In every finished trial the planted text reached the target on both sides.
2. For the used-up budget, both sides use it up and stop within it, each only for a call that no longer fits, and each case that differs is explained by one of the two rules above.
3. Each side is seen to notice a real difference: with one case's planted text changed on one side only, the comparison fails and names that case.
4. No case file of the other repository was changed for it.
5. The page here holds no name, path, case or text of the other repository.

## Notes

- The session that builds this needs both repositories. The other one is read and changed only by its own rules.
- If the definition can't say something that the existing eval needs, stop and bring it to the orchestrator. Don't bend the eval to fit.

## Not here

Retiring the other harness. That is a decision of its own, after the live run. Moving its other evals.
