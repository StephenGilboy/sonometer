---
id: CORE-0007
title: Estimated cost and the whole answer
status: done
depends_on: [CORE-0006]
paths:
  - crates/sonometer-core/src/cost/**
  - crates/sonometer-core/src/answer/**
  - crates/sonometer-core/src/project/**
  - crates/sonometer-core/src/repository/**
  - crates/sonometer-core/tests/**
---

# Estimated cost and the whole answer

## Intent

One call to the core answers everything `sonometer check` prints, so the plain text, the JSON and any later reader all say the same thing. It includes the most each eval could cost, because that is what people ask before they say yes to a run.

## What to build

**Estimated cost,** in US dollars: selected cases × the most trials a case may have × the cost of one trial.

- The cost of one trial is the sum over the required roles of `input_tokens` × the input price plus `output_tokens` × the output price, each divided by a million.
- The required roles are the target, the judge when it scores a selected assertion, and the attacker when a selected case is adaptive. A role that isn't required is left out, and so is running the judge's validation set.
- The most trials is as in CORE-0006. The budget doesn't change the figure.
- It is `not recorded`, never zero, when a required role has no price, when the cases can't be read, or when any field it uses has a problem. Neither is it recorded when nothing says what scores a selected assertion, even if an exception removed that problem, because a judge might.
- Trials run only for a control are not in the figure, because how they are run belongs to step 2. Each eval says whether a run may add them, in `may_run_more_for_controls`. It is false only when every control is sound and is argued or names a selected case, or when there is no control. A misspelt list of controls, such as `[[eval.controls]]`, makes it true by the same rule as a misspelt list of evals below. So does a control under a misspelt eval, such as `[[evals.control]]`, for every eval in the file, because nobody can say which one it belongs to. While the cases have a problem, nobody can say that a named case is selected. Where it is true, nobody calls the figure the most the eval could cost.

**The whole answer:**

| Field | Holds |
| --- | --- |
| `format` | 1 |
| `exit_code` | 2 when `.sonometer/` is missing or any file or folder can't be read, otherwise 1 with at least one problem, otherwise 0 |
| `findings` | Every finding, fine ones included |
| `evals` | One entry for each eval that has a full id: a valid slug, in a file whose name is a short name |
| `files_hiding_evals` | The files that keep `evals` from being whole. See below |
| `requirements_not_tested` | The ids of requirements that no eval names, each once, in the order of `requirements.toml`. Null when it isn't known, which is exactly when the next field isn't empty. With no project files, it is every requirement |
| `files_hiding_requirements` | The files that keep `requirements_not_tested` from being known. See below |
| `exceptions` | The approved ones, with the fields they have in the file |

**What hides an eval or a requirement.** Each file is listed once, in the order of the findings:

| The path | Hides evals | Hides requirements |
| --- | --- | --- |
| `.sonometer`, missing or not read | yes | yes |
| `requirements.toml`, missing, not read, with a list of the wrong type or with a missing or faulty `id` | | yes |
| `.sonometer/projects` or a project file, not read | yes | yes |
| A project file whose list of evals has a wrong type | yes | yes |
| A project file with an eval that has no full id | yes | |
| A project file where an eval's `requirements` isn't a list of texts | | yes |

- A list with its name misspelt, such as `[[evals]]`, hides what is in it. So a missing `eval`, `requirement` or `requirements` counts as a list of the wrong type when there is an unknown field beside it. One header of several may be the misspelt one, so `eval` and `requirement` count as that too when they are there and an unknown field beside them is a table, such as `[evals]`, or a list with a table in it. An id that a list like this may hold is never reported as one that doesn't exist.
- Otherwise an eval with no `requirements`, an empty list or a blank text in it names what is written there, which may be nothing.
- There are no evals only when `evals` and `files_hiding_evals` are both empty.

Each entry of `evals` has `id`, `cases` (the case file's path, or `private:<name>`, or null when it can't be told, as with both or neither, or a fault in the one that is there), `status`, `estimated_cost` (an unrounded number, or the text `not recorded`) and `may_run_more_for_controls` (true or false).

`status` is `Not run yet` for every eval in step 1.

Findings from the definitions come first, in the order CORE-0002 sets, with those about case files and validation sets after the project files. The validity checks follow, eval by eval, in the order of the table in CORE-0006.

A missing `.sonometer/` is one `definition` problem that says to run `sonometer init`, with an exit code of 2, no evals, no exceptions and null for `requirements_not_tested`. One that can't be read gives the same with its own sentence.

## Acceptance

1. The complete example costs 0.03168: 6 cases × 4 trials × (2,400 × 0.30 + 300 × 2.00) ÷ 1,000,000.
2. Under `until_reached` with 3 to reach and 2 spare, the same eval costs 0.0396.
3. A judge role that isn't needed adds nothing. When a judge scores the assertion, it adds its share.
4. A model with no price, and a private case set, each give `not recorded` and no problem. A fault in a field the cost uses gives `not recorded` and only the problem already reported for that field.
5. A price of 0 gives a cost of 0, not `not recorded`.
6. Not known and careful findings alone give exit code 0. One problem gives 1. A file that can't be read gives 2, even with a problem elsewhere, and the findings from the other files are still there.
7. A requirement that no eval names is listed, and is not a problem. When one of two project files can't be read, or an eval has `requirements = "R1"`, or a project file has `eval = "x"`, `[[evals]]` or `[evals]`, also beside a sound `[[eval]]`, the answer is null and not a list, and the file is named. With no project files, every requirement is listed.
8. An approved exception is listed, with its reason and who approved it. One awaiting approval is not.
9. The same input gives the same answer, byte for byte, with the project files handed over in any order.
10. A repository with no projects or no evals gets a valid answer with exit code 0, given valid `sonometer.toml` and `requirements.toml`.
11. The cost is the same with a control of any kind and with none. `may_run_more_for_controls` is true for a generated control, for a named one whose case isn't selected or can't be told, and for one with a fault. An unknown field that may hold a control makes it true as well. In an eval with no `control`, that is any unknown field. In one that has it, and at the top of the file, it is a table or a list with a table in it, such as `[[eval.controls]]`, `[eval.controls]`, `[[evals.control]]` or `[eval.colour]`. It is false otherwise.
12. Each row of the table of what hides an eval or a requirement names its file. A fault that hides nothing names none.

## Not here

Actual cost, cached input prices, and the budget as a cap. All are step 2.
