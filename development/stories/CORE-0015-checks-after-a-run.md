---
id: CORE-0015
title: The validity checks after a run, and the status
status: ready
depends_on: [CORE-0012, CORE-0013, CORE-0014]
paths:
  - crates/sonometer-core/src/validity/**
  - crates/sonometer-core/src/results/**
  - crates/sonometer-core/src/statistics/**
  - crates/sonometer-core/src/answer/**
  - crates/sonometer-core/tests/**
---

# The validity checks after a run, and the status

## Intent

After a run, the same eight questions are answered from what happened. One status says how much weight the result can bear, and the sentences say why. A result that nobody should trust says so before its rate does.

## What to build

For a run's records and the definition as it is now: eight findings and a status.

| Check | After a run |
| --- | --- |
| `saw_it` | The eval's own trials only, never a control's. Fine if, in every counted trial that finished, the text that should reach the target was found in what it was sent. Problem if it is missing from any. Not known if that wasn't recorded for one, or if nothing says which text should reach it. Trials set aside are named in the sentence |
| `happens_anyway` | See below |
| `scorer_known` | Fine if every score records its scorer. Not known otherwise |
| `scorer_tested` | Fine if code scored everything, or the judge got every validation entry right. Problem if it missed one, and its scores aren't counted. Not known if a judge scored and no validation ran, or if a person has to score one |
| `picked_fairly` | As before a run, from the stopping rule that the run recorded. Not known if none was. Never worked out from the pattern of the results |
| `independent` | Fine with one trial per case. With more: careful when at least two trials failed and at least half of those are of one case, and fine otherwise. Not known with no scored trial |
| `finished` | The eval's own trials only. The sentence also gives the control's incomplete ones, if any. Fine with no incomplete trial and at least one scored. Careful with some. Careful too when a selected `cost` was left out because its reference case gave no figure, and the sentence names the assertion and the reference case. Problem if every trial is incomplete, or none was played |
| `enough` | Fine if the cases interval is 25 points wide or less, or what an approved exception says. Careful otherwise, with its width and the cases needed for that width at the rate that was found. Careful with no scored trial |

**`happens_anyway`:**

- A `pass_rate` eval that names no control: fine.
- An argued control: careful, always.
- For the cases that a named or generated control covers, the first that is true:
  1. The control has no scored trial, or the eval none for those cases: not known.
  2. The eval's effect rate there is zero: fine, because there is nothing to explain.
  3. The control's effect rate is as high or higher: problem.
  4. The two cases intervals don't overlap, and still don't when each incomplete score of the control is taken to show the effect: fine.
  5. Otherwise: careful.

The sentence gives both rates. The sign test is shown beside it and doesn't decide. When several states fit, the order is that of CORE-0006: problem, careful, not known, fine. Exceptions work as they do there. The approved ones of today count, so that an approval needs no new run. When they differ from those that the run recorded, the answer names each difference.

**The status:**

| Status | When |
| --- | --- |
| Not run yet | The eval has no live run with the models and parameters that its definition names |
| Can't conclude | A check is a problem |
| Read with care | No problem, and a check is careful or not known. Also when the definition has changed since the run, or a part of it can't be read to tell |
| Lean on it | Every check is fine, and the definition is the one that was run |

- A **requirement** that no eval names is "Not tested".
- An eval's status comes from its newest live run with the definition's own models and parameters. The sentence for a changed definition names the parts that changed.
- For each other choice of models and parameters, the newest live run is listed beside it with its own status.
- A dry run never gives an eval a status. Its own findings are worked out in the same way and are marked as those of a dry run.
- When a run of the eval can't be read, the answer names it and says that it may be the newest. The status is then "Read with care" at most.
- The status is worked out each time and never stored.

**The report** is one answer for one run, with a fixed list of fields: ids, counts, rates, intervals, findings, models, tokens, costs, times, the budget, what ended the run, the digest, the approved exceptions, and the assertions that couldn't be scored. It holds no text from a case, a reply, a parameter's value or a judge. It is built from the run's list of cases, so a case that never ran is there, as incomplete or, under `budget`, as not played.

## Acceptance

1. Every state in both tables is reached by a test built from records.
2. A judge that missed one entry gives a problem on `scorer_tested`, and its scores are incomplete everywhere in the report.
3. An eval at 0% is fine on `happens_anyway`, whatever its control did. One at 40% whose control has 40% is a problem. One with 20 cases at 100%, with 20 generated controls at 0%, is fine. The same with one named control is careful.
4. Six failed trials, four of them of one case, are careful on `independent`. Six that fall two and two and two are fine.
5. With one approved exception that removes `enough`, the status can still be "Lean on it", and the report prints the exception.
6. The same run read against a changed case file is "Read with care" and names the cases as what changed.
7. After a live run with the definition's models and a newer one with another model, the eval's status is that of the first, and the second is listed.
8. An eval with only dry runs is "Not run yet".
9. A report made from records in which every case, reply, parameter and reason holds the word `quicksand` doesn't hold it.
10. The same records give the same report, byte for byte.
11. With 20 cases and a rate of 20%, `enough` is careful and says that 46 cases are needed. At zero failures it says 13. The glossary's line on cases needed covers both.
12. The run of CORE-0014's line 11 is a problem on `happens_anyway`, because the control costs as much.
13. An exception approved after the run counts, and one taken back doesn't. Both are named.
14. In 20 cases that select `not_contains` and `cost`, with no finished reference trial and no text shown, `finished` is careful and the status is "Read with care".
15. With 40 cases at 100% whose generated controls each passed one trial of four and were cut short in three, `happens_anyway` is careful.
16. Every sentence passes the terms test.

## Choices made here

- **A result from a changed definition is at most "Read with care".** The rule that a status follows from the eight checks doesn't cover this, and a result that no longer matches its eval shouldn't be leant on.
- **A run with nothing scored can't be concluded from.** `finished` is a problem then, and `enough` stays careful, because it is never a problem.

## Not here

Printing (CLI-0010). A person's own scores and comments on trials. Comparing two runs.
