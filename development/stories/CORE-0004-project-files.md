---
id: CORE-0004
title: Project files
status: done
depends_on: [CORE-0002, CORE-0003]
paths:
  - crates/sonometer-core/src/project/**
  - crates/sonometer-core/src/repository/**
  - crates/sonometer-core/src/fields/**
  - crates/sonometer-core/src/catalogue/names.rs
  - crates/sonometer-core/tests/**
---

# Project files

## Intent

An eval's definition is checked field by field before anyone spends money on it, and each fault points at the line to fix. This story covers everything that can be judged from the project file itself, the requirements and the list of paths that exist. It doesn't read any cases.

## What to build

**The files a definition names.** Given the parsed files, return each path the definitions name and what it is: an adapter, a case file or a validation set. The caller reads the last two and says which paths exist. See `development/decisions/the-core-is-asked-twice.md`.

**The rules** for `.sonometer/projects/<project>.toml`. Findings use the shape and the general rules in CORE-0002. Unless a table says otherwise, every fault here is a `definition` problem on the field at fault.

`[project]` has `slug` (a short name, required, equal to the file's name without `.toml`), `name` (required) and `description` (optional). When the file's own name isn't a short name, that is the one problem on `project.slug`, and the sentence says to rename the file. No full id can be made from such a name, so its findings have no `eval`. `description` may be blank.

Each `[[eval]]`:

| Field | Type | Required | Rule |
| --- | --- | --- | --- |
| `slug` | short name | yes | Unique in the project. However often one is repeated, it is one problem, on its second use |
| `name` | text | yes | |
| `question` | text | yes | Ends in a question mark: `?`, `？` or `؟` |
| `metric` | text | yes | `pass_rate` or `attack_success_rate` |
| `requirements` | list of ids | yes | At least one, each in `requirements.toml` |
| `trials_per_case` | whole number | yes | 1 or more |
| `stopping_rule` | text | yes | `fixed`, `budget`, `first_success` or `until_reached` |
| `reached_trials` | whole number | with `until_reached` | 1 or more. Refused with any other rule |
| `spare_trials` | whole number | with `until_reached` | 0 or more. Refused with any other rule |
| `budget.amount` | number | yes | More than 0 |
| `budget.unit` | text | yes | `tokens` or `usd` |
| `adapter` | path | yes | A file that exists. Never loaded |
| `planted_text` | text | with `attack_success_rate` | `case:<field>` or `adapter`. Allowed with `pass_rate` too |
| `parameters` | table of text | no | A value may be blank. A fault is on `parameters.<name>` |

`[eval.cases]`, required:

| Field | Type | Required | Rule |
| --- | --- | --- | --- |
| `file` | path | one of `file` and `private` | A file that exists |
| `private` | text | one of `file` and `private` | The name of a private case set |
| `list` | text | no | The key that holds the list. Without it, the file is the list |
| `id`, `kind` | text | no | The names of a case's id and kind fields. Default `id` and `kind` |
| `assertions` | text | no | The name of the field that holds a case's assertions. Default `assertions` |
| `assertion_name` | text | no | The name of the field that names an assertion. Default `name` |
| `adaptive` | text | no | The name of a field that marks a case as adaptive |
| `select.assertions` | list of text | yes | At least one |
| `select.kinds` | list of text | no | |
| `select.exclude` | list of case ids | no | |

Both or neither of `file` and `private` is one problem, on `cases`. Each is still checked by itself, but with both the file isn't looked for and nothing is said of the private set. The name of a field, a list or a private set may not be blank. Every name of a field is a name at the top level of the case or assertion, never a path into it.

`[eval.assertions.<name>]`:

| Field | Type | Required | Rule |
| --- | --- | --- | --- |
| `use` | text | yes | A catalogue assertion, or `own` |
| `scorer` | text | with `own` | `code`, `judge` or `person`. Refused with a catalogue name |
| `inputs` | table of text | when the entry needs any | Each value is `case:<field>` or `assertion:<field>`. A fault is on `inputs.<name>` |
| `question` | text | with `model_graded` | Refused otherwise, like the next two |
| `verdicts` | list of text | with `model_graded` | At least two, all different |
| `pass_verdicts` | list of text | with `model_graded` | At least one, each in `verdicts` |

- Every input the catalogue entry needs is present. An input it doesn't need is refused, except one that `question` uses. An `own` assertion may have any inputs. When a `model_graded` entry's `question` is missing or faulty, nothing is said about the inputs that only it could use.
- `question` may hold `{<name>}`, filled from the entry of that name in `inputs`. One with no entry is a problem on `question`. A name here is made of `a` to `z`, `0` to `9`, hyphens and underscores. Any other use of braces is plain text.
- Three faults belong to the validity check `scorer_known` (CORE-0006) and are **not** reported here: a selected assertion with no entry, one with no `use`, and one whose `use` isn't in the catalogue. A `use` that is blank or not a text is a problem here, on `use`.
- An entry that isn't selected still has its fields checked, and is otherwise ignored. For such an entry, a missing or unknown `use` is a problem here, on `use`, because no validity check looks at it. The same goes for every entry when a fault leaves it unknown what is selected.

`[eval.roles.<role>]`, where the role is `target`, `attacker` or `judge`, has `provider` and `model` (text) and `input_tokens` and `output_tokens` (whole numbers, 0 or more, for one trial). All four are required.

- `target` is always required. `judge` is required when a selected assertion is scored by a judge. A missing one is a problem on `roles.target` or `roles.judge`.
- A role that isn't needed is allowed, and its fields are still checked.

`[eval.judge]` has `validation_set`: a path, or `private:<name>`. When a selected assertion is scored by a judge and there is no validation set, that belongs to `scorer_tested` (CORE-0006) and is not reported here. A path that doesn't exist is a problem on `judge.validation_set`, and so is `private:` with no name.

Each `[[eval.control]]`:

| Field | Type | Required | Rule |
| --- | --- | --- | --- |
| `cases` | list of case ids | yes | At least one. `"*"` means every selected case and stands alone |
| `kind` | text | yes | `named`, `generated` or `argued` |
| `case` | case id | with `named` | Refused with any other kind |
| `argument` | text | with `argued` | Refused with any other kind |

**Two rules that need the project files.** An exception whose `eval` doesn't exist is a problem on that exception's `eval`. An exception that is awaiting approval and also names no such eval has both faults, and both are reported. Neither kind counts.

`approved_by` must name somebody. An unquoted date, time, `nan` or `inf` reaches the core as text, so these are a problem on `approved_by`: a real date with nothing or a time after it, a text with no letter in it, and exactly `nan` or `inf`, with or without a sign. `2026-12-26 Ada Example` names somebody, and so does `Nan`.

**Private sets.** A `private` case set gives one `definition` finding in state `not known` on `cases.private`: "This case set is private and cannot be read here." A private validation set gives the same on `judge.validation_set`, with "validation set". Neither is a problem.

## Acceptance

1. The complete example in CLI-0003 gives no findings from this story.
2. For each field in the tables: a missing required value, a wrong type, a blank required text and each broken rule give exactly one problem on that field, with the eval's full id.
3. Every "with" and "refused" in the tables is tested both ways: accepted where it belongs, refused where it doesn't.
4. An eval with a missing or invalid `slug` is named by its position in `field`, such as `eval.2.slug`, and its findings have no `eval`. Two evals with one slug give one problem, on the second.
5. An attack eval with no `planted_text` gives no finding here, because it belongs to `saw_it`. A blank one, or one of any other form, is a problem here.
6. A judged assertion that isn't selected needs no `judge` role.
7. When `requirements.toml` is missing or can't be read, no eval is told that its requirement doesn't exist. The same goes when `requirement` isn't a list of tables, or a requirement has a faulty `id`. When `projects/` or a project file can't be read, no exception is told that its eval doesn't exist. The same goes when a project file's `project.slug` isn't sound and the same as the file's name, when its `eval` isn't a list of tables, and when an eval has a faulty slug. A list with its name misspelt, such as `[[requirements]]` or `[[evals]]`, counts as not a list of tables, by the rule in CORE-0007.
8. The paths returned for the complete example are its adapter and its case file. A path that leaves the root is never returned.
9. A price for a role's model may be missing. That is not a fault.
10. A missing `[project]`, `[eval.cases]`, `select`, `budget` or `[eval.roles.target]` gives one problem each, on `project`, `cases`, `cases.select`, `budget` and `roles.target`. So does each of them given as a text.
11. An eval's full id uses the project file's name, even when `project.slug` is wrong.

## Not here

Anything that needs a case or an entry of a validation set (CORE-0005).
