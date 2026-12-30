---
name: plan-cases
description: Use before any money is spent on an eval, or when someone asks how many cases or trials it needs. Works out what a result could show and sets the budget.
---

# Plan the cases

A few cases can't show much. If 6 cases all pass, the true share of failures could still be almost half. This work says how sure a result could make you, before anybody pays for it. A trial is one attempt at one case.

If the shell can't find `sonometer`, run `node_modules/.bin/sonometer` in its place. If that is missing too, tell the person that Sonometer isn't installed here. Don't install a package that only has the same name.

## Two things you don't decide

- Ask the Owner before you do anything that costs money. The Owner is the person who answers for this repository. If nothing says who that is, ask the person who gave you this task.
- Only the Owner approves an exception. Never write `approved_by` in `.sonometer/exceptions.toml` yourself.

## Steps

The numbers here are those of the example in `.sonometer/skills/write-an-eval/SKILL.md`. Use your own eval's numbers. Every field is in `.sonometer/skills/write-an-eval/fields.md`.

1. **Count.** Run `sonometer check`. The line on `enough` says how many cases the eval selects. `trials_per_case` in the project file says how many trials each gets.

2. **See what they could show.** This is for 6 cases with 4 trials each:

```sh
sonometer plan --cases 6 --trials 4
```

   It gives two confidence intervals, each a range of true rates that fit the result. The cases interval counts each case once. Here it goes up to 45.9%, even if nothing fails. If you expect some trials to fail, add `--rate` and the rate you expect, such as 0.2.

3. **Compare with 25 points.** Sonometer calls a cases interval fine when it is no wider than that. It is a convention, and not a law.

```sh
sonometer plan --width 25
```

   It says 13 cases. If the eval has fewer, `enough` is `careful`. More trials of the same cases don't change that.

4. **Choose the trials.** Several trials of a case show whether its result changes from one attempt to the next. Write the number in `trials_per_case`. Use `stopping_rule = "fixed"`, so that every case gets the same.

5. **Set the budget.** It is the most that a run may spend. Add the `input_tokens` and `output_tokens` of each role, then multiply by the cases and the trials. The example has 2,700 tokens for a trial, so 6 cases with 4 trials take 64,800. Then add what else a run plays:
   - the trials of a control. A generated one plays each case again, so it doubles them.
   - a case that another one's cost is measured against, when the eval doesn't select it.
   - the judge's `input_tokens` and `output_tokens` once more for each entry of the validation set. When one named control stands for several cases, its trial is also judged once for each of them.

   Then leave room for the last call. Before each call a run sets aside the most that it could use, about four times what it reads, and stops when that isn't left. In the example that is about 9,900 tokens. So the budget has to be above 74,700, and 90,000 is. `.sonometer/skills/run-an-eval/SKILL.md` says how to find that number for your eval. `budget` goes with the eval's other fields, above `[eval.cases]`:

```toml
[[eval]]
trials_per_case = 4
stopping_rule = "fixed"
budget = { amount = 90000, unit = "tokens" }
```

6. **Check it.** Run `sonometer check`. It shows the estimated cost when `.sonometer/sonometer.toml` has a `[[price]]` for each model. That cost counts the trials of a control, the cases that a cost is measured against and the validation set. It doesn't say whether the budget is large enough, so compare them yourself.

## Done when

- The eval states its trials and its budget, and `sonometer check` has no `problem` with them.
- You have told the Owner how many cases the eval has, how many it takes to be fine, what a run could cost, which numbers of tokens behind that are guesses, and that nothing has been spent.
