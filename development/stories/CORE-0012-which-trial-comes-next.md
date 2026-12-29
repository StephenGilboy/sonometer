---
id: CORE-0012
title: Which trial comes next
status: done
depends_on: [CORE-0008, CORE-0009, CORE-0010, CORE-0011]
paths:
  - crates/sonometer-core/src/schedule/**
  - crates/sonometer-core/src/cost/**
  - crates/sonometer-core/src/answer/**
  - crates/sonometer-core/src/project/**
  - crates/sonometer-core/tests/**
  - crates/sonometer-types/**
  - packages/sonometer/src/commands/check.ts
  - packages/sonometer/skills/**
  - packages/sonometer/test/**
  - crates/sonometer-core/src/records/**
  - crates/sonometer-core/src/repository/mod.rs
  - crates/sonometer-core/src/scoring/**
---

# Which trial comes next

## Intent

What a run does is settled by its definition and by what has happened so far, not by chance or by the shell around it. Before a run, the same rules say how many trials there could be, so the estimated cost covers everything the run may do.

## What to build

**Next.** A pure function takes the records so far, and why the run has to stop now when it does, and returns the next thing to do: validate the judge on one entry, start a trial of a case, write a score, or end with a reason. The first record holds all that the order needs of the definition, so a definition that changes during a run can't change it. A run in which a part of the digest or the stopping rule isn't recorded doesn't start.

**Scores.** The scores of a trial come right after it. A `cost` waits until the trials of its reference case have all ended, and is recorded only once. Each score says whether it needs a judge's verdict. A run that has to stop still writes every score that is due, those that wait last, but asks no judge for any. A verdict that was already given counts.

**The order:**

1. The judge's validation set, when a judge scores a selected assertion. The whole set is always finished. If the judge missed an entry of an assertion, that assertion isn't put to the judge in any trial. If that leaves no assertion that code, a judge or a person could score, the run ends there as `stopped`, with the judge as the reason, before any trial.
2. The reference cases of `cost`, with all their trials, so that the reference figure is known before anything is compared with it. A selected one has its trials here and none in the rounds, and each is followed by the trial of its control that the rounds would have given it. Those count towards what the control needs, so one that other cases share never has more trials than its own number. When no reference trial gives a figure and nothing else is left to score, the run ends here as `stopped`, with the reference case as the reason.
3. Rounds. Round 1 has the first trial of every other selected case, in the order of the case file. After each case comes the first trial of its control, unless that has had one this round. Round 2 has the second trials, and so on.

When a run is cut, every case has then had nearly the same number of trials, and so has its control.

**The stopping rules.** A case gets no more trials once it has had enough, by the table in CORE-0010. That table also says what is missing after an early end, and what is set aside.

**Controls.** Each case that a control covers is compared with trials of the control.

- A named control's case is played once each round however many cases it covers. A generated one is played for each case it covers. An argued one is never played.
- A control gets a trial in each round in which a case it covers gets one. Under `until_reached`, it gets at most `reached_trials`.
- Under `first_success`, a control goes by the same rule as a case: it plays until it has failed for each case it covers, or has had `trials_per_case` trials, whatever its cases did. It keeps its place in each round, also after its case has stopped. The control of a selected reference case goes on right after the last trial of that case, until it has failed for it too.
- A control trial is scored once for each case it covers, with that case's assertions and inputs. This includes `cost`, against the same reference figure. Two questions to a judge that come out the same, about the same reply, are asked once.
- When the eval has a `planted_text`, the text of a covered case must not reach its control. The texts are known before the first trial: they come from the cases, or from the adapter's `sees` (CLI-0007).
- A control trial in which the covered case's planted text did reach the target shows nothing about its absence. Its score for that case is incomplete, and the reason says so. The same goes when it isn't recorded whether it did.

**A reference case** that isn't selected gets `trials_per_case` trials, or `reached_trials` under `until_reached`. It isn't scored.

**Estimated cost** now covers all of this: the selected cases, the controls, the reference cases and the validation set, each at its most, times the token estimates of the roles that each uses. A validation entry costs one judge call, at the judge's estimates. A control costs a target, and a judge for each covered case with a judged assertion. It costs an attacker too when its own case is adaptive, and when it is generated from an adaptive case, because only the adapter knows what it makes of it. `may_run_more_for_controls` leaves the answer, and `check` calls the figure the most the eval could cost if its token estimates are right and no reply has to be asked for twice. Second tries (CORE-0013) aren't in it.

It isn't recorded when any part of it can't be told, because the rest would be too low: a control with a fault or one that may be hidden by a misspelt name, a validation set that is private, has a fault or is missing without an exception, a reference case that can't be told, or one assertion of a case that names two of them.

## Acceptance

1. With cases a, b and c, a named control k for all, and 2 trials under `fixed`, the order is a, k, b, c, a, k, b, c. With generated controls, it is a, a's control, b, b's control, c, c's control, and again.
2. When the budget of the first example ends during its fifth trial, which is a's second, `fixed` has three passed or failed trials of the cases and three incomplete ones. `budget` has the same three and one incomplete one. The control has one of each under `fixed`.
3. `first_success` gives a case that fails in its second trial no third, and the others go on. Its control goes on until it has failed for every case it covers, or has had its number of trials, and keeps its place in each round. With a case and a control that fail equally often, neither fails in more runs than the other. For a control that covers one case, the same holds when the run is cut: among the pairs that are complete, as often only the one failed as only the other. A control that several cases share can be ahead of them in a run that is cut, and the pairs then lean.
4. `until_reached` with 3 to reach and 2 spare: a case that reaches in trials 1, 3 and 4 has three counted and one set aside. One that reaches only once has one counted, four set aside and two incomplete. One whose first trial reached and then failed with an error has that trial as incomplete, not set aside.
5. A judge that misses one validation entry of one of two judged assertions is never asked about that one again. When it was the only assertion, no trial starts.
6. The same records give the same next step, and replaying a finished run from its records gives the same steps.
7. A control trial that was sent the planted text of one of its two covered cases is incomplete for that one and scored for the other.
8. The complete example still costs 0.03168. With a generated control in place of the argued one it costs 0.06336. With a named one that covers all six it costs 0.03696. Each is worked out by hand in the test.
9. With a judge and a validation set of 4 entries, the estimate goes up by the judge's share of each trial and 4 calls more. The glossary's line on estimated cost says what it covers now.
10. A reference case has all its trials before any other case has one. A selected one with a generated control has as many control trials as under the rounds, and `trials_per_case` of its own at most. With 4 trials and a named control that all cases share, the control has 4 in all.
11. With an attacker at 0.001 a trial and a generated control for each of two adaptive cases with 3 trials, the attacker's share is 0.012. With a named control that isn't adaptive, it is 0.006.
12. For every stopping rule, a run by the rules never makes more trials than the estimate counted.
13. A judge that misses its first entry is still asked about the rest of the set.
14. With one selected case `a` and a reference case `r` that is selected too, `r`'s `cost` scores and those of its control come after the last trial of `r`, each once, and before the first trial of `a`. In a run that is stopped during `r`'s trials, they are recorded as incomplete before the end.
15. When `cost` is the only assertion and no reference trial gives a figure, no round starts, and the reason names the reference case. With a second assertion that code scores, the rounds go on. The same goes when a second reference case did give one.

## Choices made here

- **Rounds instead of case after case.** `picked_fairly` already says that with a spent budget the last cases may get fewer trials. Rounds make that at most one.
- **The judge finishes its set after a miss.** It costs a few calls, and shows everything that has to be mended.
- **One trial at a time.** Nothing asks for more speed yet, and it keeps the budget and the provider's limits simple.

## Not here

Carrying out a step (CLI-0008 and CLI-0009).
