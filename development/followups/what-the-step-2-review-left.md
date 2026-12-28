# What the last review of the step 2 plan left

**For:** the plans of CORE-0012 and CORE-0015. Each settles its own points here and takes them out of this file. The last one deletes it.

The findings are in `development/reviews/STEP-2-plan-3.toml`, with an example for each. This is what they ask for.

- **CORE-0012.** Every `cost` of a trial played before the reference trials have ended waits until they have, a control's included (CORE-0009). It is scored again then, and recorded only once.
- **CORE-0012.** When `cost` is the only assertion and no reference trial gives a figure, the run ends before the rounds as `stopped`, with the reference case as the reason.
- **CORE-0015.** `happens_anyway` is careful where it would be fine only because the control's incomplete scores are left out. Work it out a second time with each of them showing the effect.
