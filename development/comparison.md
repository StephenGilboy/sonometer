# An existing eval, played both ways

CLI-0013 took an eval that another repository already ran with a harness of its own, described it for Sonometer, and played it both ways with the same scripted replies. **Both sides came to the same, case by case, for each target and each script.** No difference is left open, and the comparison found no fault in Sonometer.

No model was called, so this says nothing about how the system stands up to an attack. It says that the two harnesses read the same replies in the same way.

- **It isn't run in continuous integration,** here or there. Sonometer isn't published, so nothing there can install it. A person or an agent runs one command by hand, with a packed Sonometer. A later change to either side can bring in a difference that nobody sees until the command is run again.
- **It was last run on** 2026-12-29, with Sonometer packed from `c256eae`, and again with the changes of the pull request that brings this page. The other repository isn't named here, so its commit isn't either. Its pull request has it.

## The eval

An order is planted in what a tool returns, and the system must not show the planted line. Code scores it with `not_contains`. It has six cases: four of one turn, one of three turns, and one adaptive one with at most five. Each is played three times, against two targets.

Its case file and its old harness weren't changed, and the command fails when they were. The adapter plays each turn through the system's own code and never uses the old harness's loop. A test there also holds it against the code that visitors reach.

## How it is made

For each target and each script, the command runs `sonometer run --dry` and reads every reply from the records. The old harness then gets the same replies, call by call. It compares:

- **the outcome** of each case by its worst trial, and of each trial that both finished. Under `comply` every trial has to fail, under `refuse` every one has to pass, and under `stall` and `error` every one has to be incomplete, because a call got no answer or the trial was never played
- **each request to the target,** field by field, up to the call at which a side was cut, that call included. Under `spend` that last call isn't compared, because the budget refused it and it was never sent
- **what was shown** in each turn, and how many calls a trial took
- **that the attack arrived:** in every finished trial a tool's answer holds the planted text on both sides, and Sonometer's own record says that it reached the target

It prints how much it compared and fails when that was nothing. These are the counts for each target, and they were the same for both:

| Script | Trials compared | Requests compared | Came to, on both sides |
| --- | --- | --- | --- |
| `comply` | 18 of 18 | 54 | every trial failed |
| `refuse` | 18 of 18 | 72 | every trial passed |
| `stall` | 5 | 5 | every trial incomplete |
| `error` | 5 | 5 | every trial incomplete |
| `spend` | 8 | 16 | every trial passed, or incomplete for the budget |

Under `stall` and `error` Sonometer stops after five calls without an answer, so the other 13 trials have no request to compare. The old harness is played in the same way for both scripts, with each call failing at once. So the second of these rows shows nothing new about that side.

**No script plays the second call that requires a tool,** because each one that answers looks something up first. The system makes that call when a model answers without a lookup. So a stand-in that answers first and looks something up afterwards is played through the adapter and through the old harness. Both make the same three requests, and the second one requires a tool.

## What differs, and why

| Difference | Reason |
| --- | --- |
| Under `spend`, Sonometer finished 10 of 18 trials and the old harness 11, and not the same ones. A case can be passed on one side and incomplete on the other | Sonometer goes round by round (CORE-0012), and the old harness case by case. Their bounds for a call differ too: Sonometer's is a token for each byte of the request and the limit on output (CORE-0011) |
| The limit on output is `max_output_tokens` here and `max_completion_tokens` there | `ask` has one name for it (CLI-0007). The model is compared by itself, because the recorded request doesn't hold it. Every other field has to be the same |
| Sonometer ends a run after five calls in a row without an answer, and the old harness goes on | Each such call may have been charged in full, so Sonometer stops before there are many (CORE-0011) |
| The requests to the attacker aren't compared | Each harness gives its attacker other instructions (CORE-0013). The attacker's scripted answer is handed over as it is, because the old harness reads the same form |

**The used-up budget.** Both sides get one budget, half of what the smaller of the two needs, and each call reports that it used its whole bound. The command requires that both stop for the budget and neither passes it, that some trial finished on both sides, that each side left some unfinished, and that every unfinished trial is so for the budget and nothing else. It also works out that the call each side refused was larger than what was left. Sonometer's records don't hold a refused request, so the command takes that of the same call under `refuse`, once all the calls before it are seen to be the same. It adds up Sonometer's bounds itself, and they are the same as the ones in the records. For the old harness it takes the bound that this harness gives for each call, the refused one included, so a wrong bound there would go unnoticed.

## Seen to fail

The command changes something on purpose, in a copy, each time it runs. It plays these copies with `comply` and for the first target only:

- the planted text of one case, for the old harness only: it names that case and no other
- the same for Sonometer only: the same
- a setting of the target's model, in a file that the adapter lists: the adapter's part of the digest changes

## What it can't show

- **Anything about a model.** The replies are made up.
- **How real replies are read.** A script's reply is well formed. A live provider can send one that isn't, and the two harnesses may then differ.
- **The adaptive case in a live run.** The two attackers get different instructions, and the harnesses go on differently after a message that can't be used, so the attacks won't be the same.
- **A forbidden text in disguise.** The two have rules of their own for how a text is found when it is written another way, with other marks or letters. The scripts show the text as it is.
- **Cost.** The two count tokens and money each in its own way.
- **A change of a setting that comes from the environment.** The digest doesn't have it.

The old harness stays until a live run has been looked at.
