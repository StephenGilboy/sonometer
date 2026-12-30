# Backlog

Sonometer is built in four steps, each usable alone:

1. **Definitions, the check, the catalogue and the skills.** Done.
2. **The runner, which executes an eval.** Planned below.
3. The private store, for results that can't be public.
4. The page people read results on.

Steps 3 and 4 have no stories yet. Each gets its own planning before it starts.

# Step 2

## What step 2 does

`sonometer run` plays an eval: it reaches the thing under test through the repository's adapter, plays the attacker, asks the judge, holds the budget, scores each trial and keeps the records. `sonometer report` says what was found and how much weight it can bear. A dry run does all of it with scripted models and spends nothing. A live run calls models at Cloudflare.

It leaves these out, with no placeholder for them: a private store and private case sets, a page, a person's own scores and comments, results from other tools, comparing two runs, other providers, and correcting a rate for a judge's known errors.

## Stories

Both stories in a row can be built at the same time. Each story file holds its own status.

| Order | Story | Story beside it |
| --- | --- | --- |
| 1 | [CORE-0008](stories/CORE-0008-definitions-a-run-can-use.md) Definitions that a run can use | [CORE-0009](stories/CORE-0009-scoring-a-trial.md) Scoring a trial |
| 2 | [CORE-0010](stories/CORE-0010-records-and-digest.md) The records of a run and their digest | [CORE-0011](stories/CORE-0011-budget-as-a-cap.md) The budget as a cap |
| 3 | [CLI-0007](stories/CLI-0007-adapter.md) The adapter | [CORE-0013](stories/CORE-0013-judge-and-attacker.md) What the judge and the attacker are asked |
| 4 | [CORE-0012](stories/CORE-0012-which-trial-comes-next.md) Which trial comes next | [CORE-0014](stories/CORE-0014-rates-and-comparison.md) Rates, incomplete scores and the control |
| 5 | [CLI-0008](stories/CLI-0008-dry-run.md) `sonometer run`, with scripted models | [CORE-0015](stories/CORE-0015-checks-after-a-run.md) The validity checks after a run, and the status |
| 6 | [CLI-0009](stories/CLI-0009-judge-and-attacker-in-a-run.md) Judges, attackers and controls in a run | |
| 7 | [CLI-0010](stories/CLI-0010-report.md) `sonometer report`, and each eval's status in `check` | |
| 8 | [CLI-0013](stories/CLI-0013-an-existing-eval-moved-over.md) An existing eval, moved over and compared | |
| 9 | [CLI-0011](stories/CLI-0011-live-run.md) Live runs through Cloudflare | |
| 10 | [CLI-0012](stories/CLI-0012-skills-for-running.md) The skills and the documents for running | |

CLI-0013 comes before CLI-0011 because a real eval may show that the adapter's contract has to change, and that is cheapest before anything is live.

## Spending

**No story in step 2 calls a model.** Every one is built and reviewed with scripted models or a stand-in on the same machine.

One thing spends, after the stories: Stephen's live run, F below. He starts it himself and says yes to its budget. If it shows a fault, a second run needs a new yes.

## What Stephen decided

He took the recommendation in all three on 2026-12-28, and the stories stand as they are written.

1. **How a live run signs in to Cloudflare.** Decided: an account id and a token in two environment variables, with no new package. He makes the token and keeps it safe. The safest token is one made only for Workers AI. Wrangler's sign-in can give one too, but it can do far more in the account than call models. Not chosen: Sonometer depends on Wrangler and uses its sign-in directly. There would be no token to keep, but a large package and a sign-in with wide rights. CLI-0011.
2. **How an eval is run against a second model.** Decided: `--model target=<model>` for one run. The definition isn't edited, and the model it names stays the one that decides the eval's status. Two models are two commands, each with its own budget and its own yes. Not chosen: the definition lists every target, and one command with one budget and one yes runs them all. CORE-0010, CORE-0015 and CLI-0008.
3. **Which harness is trusted while an existing eval moves over.** Decided: an agent writes the definitions in the other repository, Stephen merges them there, and the old harness stays until the live run has been looked at. Two harnesses are kept up until then. Not chosen: the old one goes as soon as the dry comparison passes, before Sonometer has made one real call. CLI-0013.

**One thing to know about the results.** An attack eval that finds something will hardly ever read "Lean on it" with one named control for all its cases. One control case is one observation, so the comparison stays "careful". With a generated control for each case, none of which shows the effect, the comparison is fine from 40 cases at a rate of 20%, and from 19 at 40%. CORE-0014 says why.

## Step 2 is done when

- **A. Scripted models.** For targets that comply, refuse, stall, error and use up the budget, a dry run gives the counts that were written down first. CLI-0008 and CLI-0009.
- **B. The budget holds.** For every script and stopping rule, no run passes its budget, also when a model reports nothing. CORE-0011, CLI-0008 and CLI-0011.
- **C. Honest results.** Every state of the eight checks and each status is reached by a test, and no report holds a transcript. CORE-0015 and CLI-0010.
- **D. An existing eval.** Moved onto Sonometer and played dry, it agrees with its own harness case by case, for each target and each script, or each difference is explained by a rule in these stories. CLI-0013.
- **E. Terms.** No replaced word appears in what the new commands print or in a skill. Each story that adds words extends the test.
- **F. One live run.** After A to E, Stephen approves and starts it, and reads its report. It isn't part of any story.

A, B, C and E run in continuous integration. D is made once in the other repository, and `development/comparison.md` holds its result. Step 2's stories are done with A to E, and every one of them is done. F is left.

# Step 1

## What step 1 does

It reads a repository's eval definitions and says what is wrong with them, what to be careful about and what can't be known before a run. It also plans how many cases are needed, estimates the most an eval could cost, and sets up a new repository.

It leaves these to step 2, with no placeholder for them: running anything, scoring, results, comparing an eval with its control, loading adapters and calling model providers.

## Stories

Both stories in a row can be built at the same time. Each story file holds its own status.

| Order | Story | Story beside it |
| --- | --- | --- |
| 1 | [PLAT-0001](stories/PLAT-0001-workspace-and-verify.md) Workspace and `pnpm verify` | None. It goes alone |
| 2 | [CORE-0001](stories/CORE-0001-statistics.md) Confidence intervals and cases needed | [CORE-0002](stories/CORE-0002-findings-and-repository-files.md) Findings and the repository's own files |
| 3 | [CORE-0003](stories/CORE-0003-catalogue.md) The catalogue | [CLI-0001](stories/CLI-0001-plan.md) `sonometer plan` |
| 4 | [CORE-0004](stories/CORE-0004-project-files.md) Project files | |
| 5 | [CORE-0005](stories/CORE-0005-cases-and-validation-sets.md) Cases and validation sets | [CLI-0002](stories/CLI-0002-reading-and-list.md) Reading `.sonometer/`, and `sonometer list` |
| 6 | [CORE-0006](stories/CORE-0006-validity-checks.md) The eight validity checks | |
| 7 | [CORE-0007](stories/CORE-0007-cost-and-the-whole-answer.md) Estimated cost and the whole answer | |
| 8 | [CLI-0003](stories/CLI-0003-check.md) `sonometer check` | |
| 9 | [CLI-0004](stories/CLI-0004-init.md) `sonometer init` | |
| 10 | [CLI-0005](stories/CLI-0005-skills.md) The four skills | |
| 11 | [CLI-0006](stories/CLI-0006-cold-agent-kit.md) The packed file and the cold-agent kit | |

## Step 1 is done when

- **A. Fixtures.** The complete example gives no problem, and each of 14 broken copies gives exactly one. CLI-0003.
- **B. Statistics.** The core gives the published figures to 0.1 of a point. CORE-0001.
- **C. Terms.** No replaced word appears in a finding, a catalogue entry or a skill. CORE-0002 starts this test, and each story that adds words extends it.
- **D. `init`.** It sets up an empty repository, and a second run changes nothing. CLI-0004.
- **E. Cold agents.** Three new agent sessions each write an eval that `sonometer check` passes. CLI-0006 prepares it. Stephen approves the three sessions, because they use his model allowance.

A to D run in continuous integration. E is run once, by hand.
