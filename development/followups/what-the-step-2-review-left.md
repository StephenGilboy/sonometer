# What the last review of the step 2 plan left

**For:** the plans of CORE-0009, CORE-0012, CORE-0015 and CLI-0009. Each settles its own points here and takes them out of this file. The last one deletes it.

The findings are in `development/reviews/STEP-2-plan-3.toml`, with an example for each. This is what they ask for.

- **CORE-0009.** `reference` may come from a field of the case, so a run can have several reference cases. When one gave no figure, `cost` is left out only for the cases that use that one, on both sides of the comparison, and those cases are named.
- **CORE-0009 and CORE-0012.** Every `cost` of a trial played before the reference trials have ended waits until they have, a control's included. It can't end an adaptive trial there either.
- **CORE-0012.** When `cost` is the only assertion and no reference trial gives a figure, the run ends before the rounds as `stopped`, with the reference case as the reason.
- **CORE-0015.** `happens_anyway` is careful where it would be fine only because the control's incomplete scores are left out. Work it out a second time with each of them showing the effect.
- **CORE-0009 or CLI-0009.** An adaptive control trial that covers several cases ends early only once it has failed for every one of them.
