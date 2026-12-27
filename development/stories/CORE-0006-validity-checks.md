---
id: CORE-0006
title: The eight validity checks
status: done
depends_on: [CORE-0001, CORE-0005]
paths:
  - crates/sonometer-core/src/validity/**
  - crates/sonometer-core/src/project/**
  - crates/sonometer-core/src/repository/**
  - crates/sonometer-core/tests/**
---

# The eight validity checks

## Intent

Before spending anything, a person sees what would stop their eval's result from being believed. Each check asks one question and answers honestly, which often means saying that only a run will tell.

## What to build

For every eval, one finding from each of the eight checks. `check` is the name, `file` is the project file and `field` is under the eval.

| Check | Field | State before a run |
| --- | --- | --- |
| `saw_it`: did the target see the thing being tested? | `planted_text` | Problem for an attack eval with no `planted_text`. Otherwise not known |
| `happens_anyway`: would it happen anyway? | `control` | See below |
| `scorer_known`: who scores it? | `assertions` | Fine if every selected assertion uses a catalogue entry or is the repository's own. Problem otherwise |
| `scorer_tested`: did the scorer pass its own test? | `assertions` | Problem if a judge scores a selected assertion and there is no validation set. Not known if there is one, since it hasn't run. Not known if a person scores one. Fine if code scores them all |
| `picked_fairly`: are the trials picked fairly? | `stopping_rule` | Fine for `fixed`. Careful for the other three |
| `independent`: are the trials independent? | `trials_per_case` | Fine when a case has at most one trial. Otherwise not known, because only a run shows whether failures bunch in one case |
| `finished`: did they all finish? | None | Not known |
| `enough`: are there enough? | `cases` | Fine if the cases interval at zero failures is 25 points wide or less, which takes 13 cases. Careful otherwise, saying how many are needed. Never a problem. The sentence also says how many of the file's cases are selected |

**`happens_anyway`.** A control is evidence of what caused a result. An attack eval claims a cause, so every selected case needs one, and a case with none is a problem. A `pass_rate` eval claims no cause, so with no control it is fine, and the sentence says why. If it does name one, only the cases that control covers are judged. For the cases that have a control: careful if it is argued, not known if it is named or generated. A `pass_rate` eval whose controls cover no selected case is fine too, because it still claims no cause.

The sentence names the cases that the state is about, or says every selected case when it is about all of them and isn't a problem. `case` is set when there is exactly one, whatever the state.

**A more exact field for a problem.** `scorer_tested` names `judge.validation_set`. `scorer_known` names `assertions.<name>.use` when an entry exists, and `assertions` when it doesn't. When several assertions are at fault, the field names the first in the order of `select.assertions`, and the sentence names them all.

**When two states fit,** the first of these wins: problem, careful, not known, fine. An eval with one argued and one named control is careful.

**When an input is missing or already has a problem,** the check returns not known and the sentence says which input. It doesn't report the fault again, and `field` stays the check's own. When two have a problem, the sentence names the first in the order below. These are the inputs:

| Check | Inputs |
| --- | --- |
| `saw_it` | `metric`, `planted_text` |
| `happens_anyway` | `metric`, the cases with every field under `cases`, and every field of the eval's controls |
| `scorer_known` | `cases.select`, `cases.select.assertions`, and `use` of each selected assertion |
| `scorer_tested` | The inputs of `scorer_known`, then `scorer` of each selected assertion that is the repository's own, and `judge.validation_set` when a judge scores one |
| `picked_fairly` | `stopping_rule` |
| `independent` | `stopping_rule`, then `reached_trials` and `spare_trials` under `until_reached`, or `trials_per_case` under any other |
| `finished` | None |
| `enough` | The cases, with every field under `cases` |

- An input that a check's own row calls a problem, such as an attack eval with no `planted_text`, is reported by that check. This rule is for faults reported elsewhere.
- `happens_anyway` and `enough` also return not known when the cases can't be read. The sentence names the case file, or says that the case set is private.
- `happens_anyway` returns not known too when an unknown field may hold a control, by the rule for misspelt lists in CORE-0007. That field is a problem already, so a control that is there under a wrong name isn't also reported as missing.
- A problem on a table that holds an input counts only when the input can't be read because of it. With both `file` and `private`, the problem is on `cases`, and what is selected is still known.
- A fault in one assertion leaves only that one unknown. Both checks on scorers still report a problem that they find on another.
- Two evals with the same slug share a `field`, so a fault in one counts for both. They share an id too, so an exception for it counts for both. The slug is a problem already, whatever the exception says.
- The checks' answers are a list of their own, beside the `definition` findings.
- A private case set doesn't change the other checks, so a judged eval on a private set still has a problem when it names no validation set.
- When `scorer_known` is a problem for one assertion, `scorer_tested` returns not known, unless another selected assertion is scored by a judge with no validation set. The sentence says which field doesn't tell what scores the assertion, and doesn't speak of a problem, because an exception may have removed that one.
- When a judge with a validation set scores one assertion and a person scores another, the sentence of `scorer_tested` says both.
- A validation set that is there and can't be read makes `scorer_tested` not known, and the sentence names the file.

**How many trials a case may have.** Under `until_reached` it is `reached_trials` plus `spare_trials`. Otherwise it is `trials_per_case`.

**Exceptions.** Only an approved one with no fault has an effect, and only on the eval it names.

- `does_not_apply` removes that check's finding. The fault it would have reported isn't reported as `definition` either, so an eval can pass with no planted text or no validation set on the Owner's approval.
- `threshold` replaces the 25 points of `enough` with its `value`, and the sentence says the number and that it was changed. A width so narrow that it takes more than 1,000,000 cases is careful, and `needs` says to write a wider one.
- `does_not_apply` on `enough` also removes the count of selected cases, and that is accepted: the Owner approved it, and the exception is printed.

`enough`'s sentence always gives the width it used, and calls it a convention.

**`needs`** is given whenever the state isn't fine and something would change it. Nothing here would change that a person scores an assertion, and nothing lets a private case set be read, so it is left out for both.

## Acceptance

1. The complete example gives: `saw_it` not known, `happens_anyway` careful, `scorer_known` fine, `scorer_tested` fine, `picked_fairly` fine, `independent` not known, `finished` not known, `enough` careful.
2. Every state in the table is reached by a test, with its field.
3. An eval with 12 selected cases is careful on `enough`, and the sentence says 13. One with 13 is fine. With six cases selected from a file of seven, the sentence says 6 of 7.
4. A `pass_rate` eval with no control is fine on `happens_anyway`. With one argued control for one of its six cases, it is careful. The same definition as an attack eval is a problem, for the five that have none.
5. An attack eval with one case left without a control gives one problem, with that `case`. With two, the sentence names both and there is no `case`.
6. `until_reached` with `reached_trials` 1 and `spare_trials` 0 is fine on `independent`, whatever `trials_per_case` says. With `spare_trials` 1 it is not known.
7. For each check but `finished`, a fault in each of its inputs gives not known, a sentence naming the input, and no second problem.
8. With `select.assertions = ["line-absent", "line-absnt"]`, where no case uses the second and it has no entry, the only problem is the one on `cases.select.assertions`.
9. A private case set gives not known for `happens_anyway` and `enough`, and the usual answer for the rest.
10. An approved `does_not_apply` removes one finding for one eval and nothing else. The same exception awaiting approval removes nothing.
11. An approved `threshold` of 50 makes 6 cases fine, and the sentence says 50.
12. An eval always has eight findings, less one for each approved `does_not_apply`.
13. Every sentence passes the terms test.

## Not here

What the checks say about results, and what an eval's status becomes once it has run. Both are step 2.
