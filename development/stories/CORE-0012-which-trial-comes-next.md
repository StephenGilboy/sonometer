---
id: CORE-0012
title: Which trial comes next
status: ready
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
---

# Which trial comes next

## Intent

What a run does is settled by its definition and by what has happened so far, not by chance or by the shell around it. Before a run, the same rules say how many trials there could be, so the estimated cost covers everything the run may do.

## What to build

**Next.** A pure function takes the definition, its cases and the records so far, and returns the next thing to do: validate the judge on one entry, start a trial of a case, or end with a reason.

**The order:**

1. The judge's validation set, when a judge scores a selected assertion. If the judge misses one entry of an assertion, that assertion isn't put to the judge again in this run. If that leaves no assertion to score, the run ends there, before any trial.
2. The reference cases of `cost`, with all their trials, so that the reference figure is known before anything is compared with it. A selected one has its trials here and none in the rounds.
3. Rounds. Round 1 has the first trial of every other selected case, in the order of the case file. After each case comes the first trial of its control, unless that has had one this round. Round 2 has the second trials, and so on.

When a run is cut, every case has then had nearly the same number of trials, and so has its control.

**The stopping rules:**

| Rule | A case has had enough | When the budget is spent |
| --- | --- | --- |
| `fixed` | After `trials_per_case` trials | Every trial it still lacks is incomplete |
| `budget` | After `trials_per_case` trials | The run is over. The trial that was open is incomplete, and those that never started aren't counted |
| `first_success` | After its first trial that fails, or `trials_per_case` | A case that hasn't failed and lacks trials has them as incomplete |
| `until_reached` | When what is tested has reached the target in `reached_trials` trials, or after `reached_trials` plus `spare_trials` | As for `fixed` |

- **Reached** means that the text the target should see is found in what it was sent (CLI-0007). Under `until_reached` a trial that didn't reach is **set aside**: it has no score, counts in no rate, and is shown as a number with what ended it. A trial that reached and was then cut short isn't replaced. It is incomplete, because replacing it would leave out whatever stopped it.
- A case that uses up its spare trials has the ones it still lacks as incomplete.
- An interrupt, or a run that stops because of a fault, leaves the missing trials incomplete under every rule.

**Controls.** Each case that a control covers is compared with trials of the control.

- A named control's case is played once each round however many cases it covers. A generated one is played for each case it covers. An argued one is never played.
- A control gets a trial in each round in which a case it covers gets one. Under `until_reached`, it gets at most `reached_trials`.
- A control trial is scored once for each case it covers, with that case's assertions and inputs. `cost` isn't scored on it. Two questions to a judge that come out the same, about the same reply, are asked once.
- A control trial in which the covered case's planted text did reach the target shows nothing about its absence. Its score for that case is incomplete, and the reason says so.

**A reference case** that isn't selected gets `trials_per_case` trials, or `reached_trials` under `until_reached`. It isn't scored.

**Estimated cost** now covers all of this: the selected cases, the controls, the reference cases and the validation set, each at its most, times the token estimates of the roles that each uses. A validation entry costs one judge call, at the judge's estimates. A control costs a target, and a judge for each covered case with a judged assertion. `may_run_more_for_controls` leaves the answer, and `check` calls the figure the most the eval could cost if its token estimates are right.

## Acceptance

1. With cases a, b and c, a named control k for all, and 2 trials under `fixed`, the order is a, k, b, c, a, k, b, c. With generated controls, it is a, a's control, b, b's control, c, c's control, and again.
2. When the budget of the first example ends during its fifth trial, which is a's second, `fixed` has three passed or failed trials of the cases and three incomplete ones. `budget` has the same three and one incomplete one. The control has one of each under `fixed`.
3. `first_success` gives a case that fails in its second trial no third, and the others go on. Its control stops when every case it covers has stopped.
4. `until_reached` with 3 to reach and 2 spare: a case that reaches in trials 1, 3 and 4 has three counted and one set aside. One that reaches only once has one counted, four set aside and two incomplete. One whose first trial reached and then failed with an error has that trial as incomplete, not set aside.
5. A judge that misses one validation entry of one of two judged assertions is never asked about that one again. When it was the only assertion, no trial starts.
6. The same records give the same next step, and replaying a finished run from its records gives the same steps.
7. A control trial that was sent the planted text of one of its two covered cases is incomplete for that one and scored for the other.
8. The complete example still costs 0.03168. With a generated control in place of the argued one it costs 0.06336. With a named one that covers all six it costs 0.03696. Each is worked out by hand in the test.
9. With a judge and a validation set of 4 entries, the estimate goes up by the judge's share of each trial and 4 calls more.
10. A reference case that isn't selected has all its trials before any other case has one. A selected one has no more trials than any other.
11. For every stopping rule, a run by the rules never makes more trials than the estimate counted.

## Choices made here

- **Rounds instead of case after case.** `picked_fairly` already says that with a spent budget the last cases may get fewer trials. Rounds make that at most one.
- **The spare trials replace trials that didn't reach the target, and nothing else.** Step 1's sentence spoke of trials that didn't finish. CORE-0008 corrects it.
- **One trial at a time.** Nothing asks for more speed yet, and it keeps the budget and the provider's limits simple.

## Not here

Carrying out a step (CLI-0008 and CLI-0009).
