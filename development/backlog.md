# Backlog

Sonometer is built in four steps, each usable alone:

1. **Definitions, the check, the catalogue and the skills.** Planned below.
2. The runner, which executes an eval.
3. The private store, for results that can't be public.
4. The page people read results on.

Steps 2 to 4 have no stories yet. Each gets its own planning before it starts.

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
