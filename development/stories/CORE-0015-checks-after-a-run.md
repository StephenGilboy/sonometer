---
id: CORE-0015
title: The validity checks after a run, and the status
status: done
depends_on: [CORE-0012, CORE-0013, CORE-0014]
paths:
  - crates/sonometer-core/src/validity/**
  - crates/sonometer-core/src/results/**
  - crates/sonometer-core/src/statistics/**
  - crates/sonometer-core/src/answer/**
  - crates/sonometer-core/src/project/**
  - crates/sonometer-core/src/prompts/validation.rs
  - crates/sonometer-core/src/repository/**
  - crates/sonometer-core/src/records/digest.rs
  - crates/sonometer-core/tests/**
  - development/notes/CORE-0014.md
  - packages/sonometer/test/core.test.ts
---

# The validity checks after a run, and the status

## Intent

After a run, the same eight questions are answered from what happened. One status says how much weight the result can bear, and the sentences say why. A result that nobody should trust says so before its rate does.

## What to build

For a run's records and the definition as it is now: eight findings and a status.

| Check | After a run |
| --- | --- |
| `saw_it` | The eval's own trials only, never a control's. Fine if, in every counted trial that finished, the text that should reach the target was found in what it was sent. Problem if it is missing from any. Not known if that wasn't recorded for one, if nothing says which text should reach it, or if no trial finished. Trials set aside are named in the sentence |
| `happens_anyway` | See below |
| `scorer_known` | Fine if every score records its scorer. Not known otherwise, or with no score at all |
| `scorer_tested` | Fine if code scored everything, or the judge got every validation entry right. Problem if it missed one, and its scores aren't counted. An entry for which it gave no usable verdict counts as missed. Not known if a judge scored and no validation ran, if it has missed nothing and wasn't asked about every entry, or if a person has to score one |
| `picked_fairly` | As before a run, from the stopping rule that the run recorded. Not known if none was. Never worked out from the pattern of the results |
| `independent` | Fine when no case has more than one scored trial. With more: careful when at least two of the failed trials, and at least half of them, are of one case, and fine otherwise. Not known with no scored trial |
| `finished` | The eval's own trials only. The sentence also gives the control's incomplete ones, if any. Fine with no incomplete trial and at least one scored. Careful with some. Careful too when a selected `cost` was left out because its reference case gave no figure. The sentence names the assertion and the reference case. Careful too when a selected case was never played under a spent `budget`. Problem if nothing was scored. Not known if the stopping rule isn't recorded and nothing else is wrong |
| `enough` | Fine if the cases interval is 25 points wide or less, or what an approved exception says. Careful otherwise, with its width and the cases needed for that width at the rate that was found. The sentence says how many cases the interval is about. Careful with no rate |

**`happens_anyway`:**

- A `pass_rate` eval that names no control: fine.
- An attack eval with a selected case that no control covers: problem, as before a run.
- An argued control: careful, always.
- For the cases that a named or generated control covers, the first that is true:
  1. A side has no rate there: not known, with the reason. It has no scored trial, no complete case under `first_success`, or no recorded stopping rule.
  2. The eval's effect rate there is zero: fine, because there is nothing to explain. Careful when one of the eval's trials there is incomplete, or when one of those cases has no scored trial of the eval, because it could have shown the effect.
  3. The control's effect rate is as high or higher: problem.
  4. The two cases intervals don't overlap, with the eval's on top: fine, if this holds in every reading that the records allow. All four have to be true:
     - The eval's lower end is above the control's upper end at the worst too, with each incomplete score of the control showing the effect and each of the eval's not showing it.
     - Each of those cases has a scored trial of the eval. One that a person scores, that was left out or that a spent `budget` never reached is in no rate and in no bound. On the control's side each has something scored or incomplete, because the worst reading counts what is incomplete. The sentence still says how many have nothing scored.
     - The run ended as `done`, or the covered cases have the same number of scored trials. A shared control that is ahead in a run that was cut can make the attack look stronger than it is, and under a spent `budget` nothing else shows it.
     - No control case stands for more covered cases than another. Otherwise the control's rate can hide that most control cases show the effect.
  5. Otherwise: careful, and the sentence says why.

A problem stays one when something is incomplete or the run was cut, and the sentence then says that a whole run may differ. Doubt never gives a better status.

The sentence gives both rates and names no more cases than the eval's rate is about. It also says in how many cases a side has nothing scored. The sign test is shown beside it and doesn't decide. When several states fit, the order is that of CORE-0006: problem, careful, not known, fine. Exceptions work as they do there. The approved ones of today count, so that an approval needs no new run. When they differ from those that the run recorded, the answer names each difference.

**The status:**

| Status | When |
| --- | --- |
| Not run yet | The eval has no live run with the models and parameters that its definition names |
| Can't conclude | A check is a problem |
| Read with care | No problem, and a check is careful or not known. Also when the definition has changed since the run, or a part of it or `exceptions.toml` can't be read to tell, or the run has no rate |
| Lean on it | Every check is fine, and the definition is the one that was run |

- A **requirement** that no eval names is "Not tested".
- An eval's status comes from its newest live run with the definition's own models and parameters. The sentence for a changed definition names the parts that changed.
- For each other choice of models and parameters, the newest live run is listed beside it with its own status.
- A dry run never gives an eval a status. Its own findings are worked out in the same way and are marked as those of a dry run.
- When a run of the eval can't be read, the answer names it and says that it may be the newest. The status is then "Read with care" at most.
- The status is worked out each time and never stored.

**The report** is one answer for one run, with a fixed list of fields: ids, counts, rates, intervals, findings, models, tokens, costs, times, the budget, what ended the run, the digest, the approved exceptions, the assertions that couldn't be scored, the commit, the estimated cost, how the judge did, and the names of the parameters. It holds no text from a case, a reply, a parameter's value or a judge. It is built from the run's list of cases, so a case that never ran is there, as incomplete or, under `budget`, as not played.

## Acceptance

1. Every state in both tables is reached by a test built from records.
2. A judge that missed one entry gives a problem on `scorer_tested`. Its scores are left out everywhere in the report, and a remark names them.
3. An eval at 0% is fine on `happens_anyway`, whatever its control did. One at 40% whose control has 40% is a problem. One with 20 cases at 100%, with 20 generated controls at 0%, is fine. The same with one named control is careful.
4. Six failed trials, four of them of one case, are careful on `independent`. Six that fall two and two and two are fine, and so are two in two cases.
5. With one approved exception that removes `enough`, the status can still be "Lean on it", and the report prints the exception.
6. The same run read against a changed case file is "Read with care" and names the cases as what changed.
7. After a live run with the definition's models and a newer one with another model, the eval's status is that of the first, and the second is listed.
8. An eval with only dry runs is "Not run yet".
9. A report made from records in which every case, reply, parameter and reason holds the word `quicksand` doesn't hold it.
10. The same records give the same report, byte for byte.
11. With 20 cases and a rate of 20%, `enough` is careful and says that 46 cases are needed. At zero failures it says 13. The glossary's line on cases needed covers both.
12. The run of CORE-0014's line 11 is a problem on `happens_anyway`, because the control costs as much.
13. An exception approved after the run counts, and one taken back doesn't. Both are named.
14. In an attack eval with 20 cases that select `not_contains` and `cost`, where no reference trial finished and no text appears, `finished` is careful and the status is "Read with care".
15. Every sentence passes the terms test.

## Choices made here

- **A result from a changed definition is at most "Read with care".** The rule that a status follows from the eight checks doesn't cover this, and a result that no longer matches its eval shouldn't be leant on.
- **A run with nothing scored can't be concluded from.** `finished` is a problem then, and `enough` stays careful, because it is never a problem.

## Not here

Printing (CLI-0010). A person's own scores and comments on trials. Comparing two runs.
