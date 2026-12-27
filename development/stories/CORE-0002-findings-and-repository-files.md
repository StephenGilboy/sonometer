---
id: CORE-0002
title: Findings and the repository's own files
status: done
depends_on: [PLAT-0001]
paths:
  - crates/sonometer-core/src/finding/**
  - crates/sonometer-core/src/fields/**
  - crates/sonometer-core/src/repository/**
  - crates/sonometer-core/tests/**
---

# Findings and the repository's own files

## Intent

When something is wrong in `.sonometer/`, a person reads one plain sentence, sees the file and the field, and fixes it. They see every fault at once, and one fault never shows up as several. This story sets that shape for every later story and applies it to the three files that describe the repository itself.

## A finding

| Field | Holds |
| --- | --- |
| `check` | The name of a validity check, or `definition` for any other rule |
| `state` | `fine`, `careful`, `problem` or `not known` |
| `eval` | The eval's full id, such as `the-chat/planted-text`. Left out when the finding isn't about one eval |
| `case` | The case's id as its file writes it, only when exactly one case is concerned |
| `file` | The path from the repository's root, such as `.sonometer/requirements.toml` |
| `field` | The dotted path in that file |
| `sentence` | One plain sentence |
| `needs` | One plain sentence saying what would change the state, when something would |

**Field paths.** An item in a list of tables is named by its `slug` or `id`: `eval.planted-text.question`, `requirement.R1.id`. With neither, or with an invalid one, it is named by its position from 1: `exception.1.approved_by`. A list of plain values is named as a whole: `eval.planted-text.requirements`. `field` is left out when a file is missing from `.sonometer/`, when a file can't be read, and for the check `finished`, which reads nothing. When `.sonometer/` itself is missing, `file` is `.sonometer`.

**One fault, one problem.** A fault is reported once, where it was made. Nothing that depends on a faulty value reports it again.

**Order.** Findings come out in the same order every time: `sonometer.toml`, `requirements.toml`, project files by name, `exceptions.toml`, and within a file in the order of the field tables in the stories. Items in a list keep their position, and an unknown field comes after the known ones beside it, by name.

## Rules for every field

- A missing required field, an unknown field and a wrong type are each a problem on that field.
- A required table that is missing, or that isn't a table, is one problem on the table's own name. Nothing inside it is reported. This covers `[project]`, `[eval.cases]`, `select`, `budget` and a required role, for example. The same goes for a list of tables that isn't one.
- A required text is not blank once spaces are trimmed. A blank one is a problem.
- A **short name** is made of `a` to `z`, `0` to `9` and hyphens, and starts with a letter. An accented letter is not allowed.
- A **full id** joins two short names with `/`: the project's and the eval's.
- A **path** is relative to the repository's root. One that is absolute, or that leaves the root through `..`, is a problem, and Sonometer never opens it. `\` separates folders as `/` does, and a letter and a colon at the start, as in `C:`, is absolute, so that Windows is no way round this. `.` is allowed.
- A whole number may be written `4` or `4.0`.

## The files

The core receives each file already parsed, or the fact that it is missing, or the fact that it can't be read and why. A file **can't be read** when it can't be parsed, can't be opened, or is a link that leads outside the repository. `projects/` and `.sonometer/` themselves can be in that state too. It is never treated as missing or as empty. A missing `sonometer.toml` or `requirements.toml` is a problem. `exceptions.toml` and `projects/` may be missing. A file or folder that can't be read is one problem naming its path, with the reason in the sentence, and the line when the parser gives one, and the others are still judged.

**`sonometer.toml`**

| Field | Type | Required | Rule |
| --- | --- | --- | --- |
| `format` | whole number | yes | `1` |
| `slug` | short name | yes | |
| `name` | text | yes | |
| `results` | path | no | Default `.sonometer/results` |
| `[[price]]` `provider` | text | yes | |
| `[[price]]` `model` | text | yes | The provider's own id for the model |
| `[[price]]` `input_per_million` | number | yes | US dollars, 0 or more |
| `[[price]]` `output_per_million` | number | yes | US dollars, 0 or more |
| `[[price]]` `cached_input_per_million` | number | no | US dollars, 0 or more |
| `[[price]]` `read_on` | date | yes | |
| `[[price]]` `source` | text | yes | A link. Never opened or checked |

Where two prices name the same provider and model, the one with the later `read_on` is used. On the same day, the one lower in the file is used. When the one to use, or one that might be it, has a fault in its provider, model, date or either required amount, there is no price, and not an older one in its place.

**`requirements.toml`** holds `[[requirement]]` tables. Each has `id` (text in the repository's own form, unique; however often one is repeated, it is one problem, on its second use), `text` (one sentence) and `source` (a path or a link, never opened or checked). All three are required. A file with none is allowed.

**`exceptions.toml`** holds `[[exception]]` tables:

| Field | Type | Required | Rule |
| --- | --- | --- | --- |
| `eval` | full id | yes | |
| `check` | text | yes | One of the eight validity checks, never `definition` |
| `change` | text | yes | `does_not_apply` or `threshold` |
| `threshold` | text | with `threshold` | `fine_width`, which belongs to `enough` only |
| `value` | number | with `threshold` | Points, more than 0 and at most 100 |
| `reason` | text | yes | |
| `approved_by` | text | no | Missing or blank means it is awaiting approval |

`threshold` and `value` are refused with `does_not_apply`. An exception awaiting approval is a problem on `approved_by`, names its eval, and changes nothing else. An exception with any other fault changes nothing either, and every finding inside an exception names its eval when `eval` is valid.

When `change` has a fault, `threshold` and `value` are not asked for. One that is there still has its own type and rule checked, and a `threshold` is refused when the check is sound and isn't `enough`. In the same way, a faulty `check` isn't also a fault of `threshold`. With `change = "threshold"` and any check but `enough`, there is one problem on `threshold`, whether it is there or not and whatever it holds, and `value` isn't asked for. One that is there still has its own rule checked.

The eight validity checks are `saw_it`, `happens_anyway`, `scorer_known`, `scorer_tested`, `picked_fairly`, `independent`, `finished` and `enough`.

## Acceptance

1. A valid set of the three files gives no findings. So does one with no prices, no requirements and no `exceptions.toml`.
2. For each field in the tables, a missing required value, a wrong type and a blank required text each give exactly one problem, naming the file and the field.
3. An unknown field gives one problem on that field, at the top of a file and inside a table.
4. Two requirements with the id `R1` give one problem on `requirement.R1.id`.
5. An exception with no `approved_by`, and one with a blank `approved_by`, each give one problem on `exception.1.approved_by` in `.sonometer/exceptions.toml`, with the exception's eval.
6. Three faults in two files give three problems in one answer, in the order above.
7. A missing `requirements.toml` gives one problem that names the file and has no `field`. So does each reason that a file can't be read, for each of the three files, for a project file and for `projects/`. The sentences differ by reason. A missing `exceptions.toml` gives none.
8. `/etc/passwd`, `../other` and `a/../../b` are each a problem as `results`. `a/../b` is not.
9. The later of two prices is used, and the lower one in the file when the days match.
10. `price = 3` and `requirement = "R1"` each give one problem, on `price` and on `requirement`.
11. Every sentence passes the terms test: none of the replaced words in the glossary, as a whole word, in any letter case or in the plural (`criteria` counts). The test also shows that it does catch one, and that `factor` is not caught.

## Choices made here

- Two exceptions that name the same eval and check are a problem on the second one's `check`, because they could disagree. A third is a problem on its own `check`. The first still counts.
- `eval` in an exception is checked against the evals that exist in CORE-0004, not here.

## Not here

Project files (CORE-0004), case files (CORE-0005), and what an approved exception does (CORE-0006).
