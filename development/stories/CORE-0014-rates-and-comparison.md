---
id: CORE-0014
title: Rates, incomplete scores and the control
status: done
depends_on: [CORE-0010, CORE-0011]
paths:
  - crates/sonometer-core/src/results/**
  - crates/sonometer-core/src/statistics/**
  - crates/sonometer-core/tests/results*
  - crates/sonometer-core/tests/statistics*
  - crates/sonometer-core/src/scoring/mod.rs
  - crates/sonometer-core/tests/budget_cost.rs
  - development/notes/CORE-0011.md
---

# Rates, incomplete scores and the control

## Intent

A person sees the rate that a run found, how far the truth may be from it, what the incomplete trials could change, and what happened without the thing being tested. Every figure follows from the records, and none hides what is missing.

## What to build

A pure function from a run's records to its figures.

**Counts.** For the eval, and for each case: trials passed, failed, incomplete, set aside and with no outcome. Incomplete ones include those that never started, as CORE-0010 counts them. The same for each assertion.

**The rate** is over the eval's own scored trials, passed or failed. It is the pass rate or the attack success rate, as the metric says. A trial passes or fails as a whole, by CORE-0009. With no scored trial there is no rate, and the answer says so. It is never 0%. When the stopping rule isn't recorded there is no rate either, with that as the reason, because nobody can say what may be counted. A rate over more than 1,000,000 trials is refused, and so is a share of more than 1,000,000 cases. Assertions that couldn't be scored in this run are named beside the rate, and for a `cost`, the cases it was left out for (CORE-0009). A trial for which nothing could be scored has no outcome. Such trials are counted by themselves, together with those that such a case is missing, outside every rate, interval and bound, and their number and their cases are named wherever the rate is. A judge whose validation was cut before it missed anything leaves nothing out: what is missing is incomplete.

**Both intervals** of CORE-0001 go with the rate. The trials interval has `n` = scored trials. The cases interval has `n` = cases with at least one scored trial, and `x` = rate × `n`.

**Incomplete trials.** Beside the rate: what it would be if every incomplete trial had passed, and if every one had failed. With none incomplete, neither is shown.

**Under `first_success`** no rate over trials is given, because the rule stops counting when a case fails. The figure is the share of cases with at least one failed trial, and only the cases interval goes with it. A case that has no fail and an incomplete trial is an incomplete case. It is outside the share and the interval, as an incomplete trial is outside a rate, and the two bounds take it in. For a `pass_rate` eval it is the share of cases with none. With no complete case there is no share, and the answer says so.

**Cases that failed at least once** are counted under every rule, so that a case can be read as being as bad as its worst trial.

**The effect rate** is the attack success rate for an attack eval, and otherwise the pass rate.

**The control's side** is worked out over the cases that a named or generated control covers:

- The eval's effect rate over those cases, and the control's over its scores for them.
- Both sides, and the sign test, use the same assertions for each case: those that could be scored for it in this run.
- The control's side counts a trial of a control once for each case that it covers. Neither side has a trials interval, because several readings of one reply aren't independent.
- The cases interval of the control's side has `n` = the control cases with a pass or fail in the rate. Under `first_success` it is those with a complete case. One named control is one case, however many it covers, and two named controls with one control case are one.
- Under `first_success`, both are shares of cases. A case is complete on the control's side by the same rule as on the eval's.

**The sign test.** It is shown over the cases that have a control of their own, which generated controls give. For each case with a scored trial on both sides, its effect rate is compared with its control's. Under `first_success`, a pair is a case that is complete on both sides, and whether it failed is compared with whether its control did. Beside the p-value stand the cases that are no pair, and the pairs with more scored trials on one side, because many of them can make it wrong. The exact two-sided p-value comes from the cases where they differ. With no difference anywhere it is 1. With fewer than six such pairs of case and control, it reads "too few cases to tell" and gives no number. No test that takes repeated trials as independent is ever shown.

**Tokens and cost.** The recorded tokens for each role, with the calls that have none, and the actual cost by CORE-0011. In a run with no End the last call may have left no record. The answer says so beside the sums, and the cost isn't recorded, only "at least".

## Acceptance

1. The six rows of CORE-0001's table, given as records, come out with the same rates and intervals.
2. With 20 trials of which 4 failed, 12 passed and 4 are incomplete, an attack eval has a rate of 25%. The bounds are 20% and 40%.
3. A run with only incomplete trials has no rate, in every place where one could be.
4. Trials that were set aside change no rate, no interval and no bound, and are counted.
5. Under `first_success` with 6 cases of which 2 failed, the figure is 2 of 6 cases, and no field holds a rate over trials. With 2 failed, 3 passed and 1 incomplete, it is 2 of 5, with bounds of 2 of 6 and 3 of 6.
6. The sign test gives 0.03125 for six cases that all differ one way, 0.21875 for five of six, and 1 when none differs, checked against a second source. Five cases give the text and no number.
7. A named control that covers ten cases has `n` = 1 on its side, and no sign test.
8. A trial with two assertions, one failed and one passed, counts once in the rate and once for each assertion.
9. Counts of cases, trials and assertions add up for any records: property test.

10. A `fixed` run of 6 cases and 4 trials that was cut after 10 passed trials has 14 incomplete ones, when the budget ended it and when it has no End.
11. In 20 cases that select `not_contains` and `cost`, every trial of the eval and of its generated controls breaks only the cost limit. Both effect rates are 100%.
12. Of two cases that select only `cost`, one has a reference case that gave no figure. With 4 trials each, of which that case is missing one, 4 trials have no outcome. They are in no rate, interval or bound, and their number and the case are given.

## Choices made here

- **A trial with no outcome is a count of its own.** The orchestrator settled this in the plan review of CORE-0009. Counted as incomplete, it would widen the bounds by something that no trial could change.
- **One named control counts as one case.** It asks one question, and says little about what the target would do with another. This has a price that people need to know: with one case, the control's interval reaches 97.5% even when it never shows the effect. So an eval that finds something can be "fine" against it only with 146 cases that all show the effect. In practice it stays careful. Generated controls, one for each case, can do better.

## Not here

What the figures mean (CORE-0015). Comparing two runs. Resampling cases, which covers the truth less often than it claims when there are few.
