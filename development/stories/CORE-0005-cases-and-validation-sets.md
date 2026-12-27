---
id: CORE-0005
title: Cases and validation sets
status: done
depends_on: [CORE-0004]
paths:
  - crates/sonometer-core/src/cases/**
  - crates/sonometer-core/src/project/**
  - crates/sonometer-core/src/repository/**
  - crates/sonometer-core/src/fields/**
  - crates/sonometer-core/tests/**
---

# Cases and validation sets

## Intent

Sonometer works with the case files a repository already has, in the shape they already have, and never writes to them. It works out which cases an eval really tests and catches a definition that doesn't fit its cases, and says how many cases it left out, so that a mistake is easy to see.

## What to build

**Reading a case file.** Take the list, and from each case its id, its kind, its assertions' names, and the fields the definition names. Ignore every other field. Kinds are the repository's own labels and mean nothing to Sonometer. An id, a kind and an assertion's name are texts that aren't blank. Any other value, a number included, counts as missing and is reported where a missing one would be. While a problem with an id is reported on `cases.file`, an id that a definition names and the file lacks isn't reported, because it may be the same fault. In the same way, a name in `select.assertions` that no case uses isn't reported while there is a problem on `cases.assertions` or `cases.assertion_name`. An assertion that isn't a table has no name.

**Selecting.** A case is selected when it has at least one assertion named in `select.assertions`, its kind is in `select.kinds` if that is given, and its id isn't in `select.exclude`. A case is scored only on the selected assertions. A case with no assertions field is allowed and never selected, because a control case may have none.

When a field under `cases` has a problem of its own, or a private set is named, the cases aren't looked at. Nobody can say then which ones were meant, so nothing in the table below is reported for that eval, except about its validation set, and its cases count as not known.

**Faults.** Each is one `definition` problem in the project file, on a field under the eval:

| Fault | Field |
| --- | --- |
| The file, or the key named by `list`, doesn't hold a list | `cases.list` when it is given, otherwise `cases.file` |
| An item in the list isn't a table, a selected case has no id, or an id is used twice | `cases.file` |
| A case has no kind, when `select.kinds` is given | `cases.kind` |
| A case's assertions field is there and isn't a list | `cases.assertions` |
| An assertion in a case has no name | `cases.assertion_name` |
| No case is selected | `cases.select` |
| No case in the file uses a name in `select.assertions` | `cases.select.assertions` |
| An id in `select.exclude` isn't in the file | `cases.select.exclude` |
| A control's `cases` holds an id that isn't in the file | `control.<n>.cases` |
| A case is covered by two controls | `control.<n>.cases`, of the second |
| A named control's `case` isn't in the file. It need not be selected | `control.<n>.case` |
| In a selected case, the field that `planted_text` names is missing, blank or not a text | `planted_text` |
| A selected case, or its assertion, lacks the field that an input names, or holds the wrong type | `assertions.<name>.inputs.<input>` |
| The case named by `cost`'s `reference` isn't in the file | `assertions.<name>.inputs.reference` |
| A selected case is adaptive and there is no attacker role | `roles.attacker` |

- When the list can't be found or holds something that isn't a table, that is the only problem reported from this table.
- When no case is selected, that is the only problem on `cases` and `assertions`.
- A field whose value is null is missing. A case is adaptive when the field named by `adaptive` is there and not null.
- One fault in several cases is one finding, and the sentence names the cases. `case` is set only when one case is concerned, and only by an id of its own. A case with no id, or with one that another case has too, is named by its place in the list, from 1.
- Two different faults on one field are two findings, in the order of the table, such as a selected case with no id and an id that two others share.
- A field that cases lack is reported once, at the first place the definition names it: `planted_text`, then `assertions`. Where several assertions share the fault, `field` names the first in the order of `select.assertions`, and the sentence names them all.
- What is wrong with a field that inputs name is one of four things: it is missing, it isn't a text, it isn't a list of texts, or it doesn't name a case. Each is a finding of its own, which names only the assertions and cases where that is so. A case already reported on `planted_text` isn't reported again for the same field.
- An input is looked for in the selected cases that have that assertion, because the others aren't scored on it. When a case has two assertions of that name, both are looked at. An input that isn't used, or that has a fault in the definition, isn't looked for.
- A case covered by three controls is one problem, on the second. A control covers the cases whose ids it lists, selected or not, and `*` covers every selected case. A control whose `cases` has a fault covers none.
- A control's `case` is looked for only when its `kind` is `named`. With a faulty `kind` it may not belong there.
- An attacker isn't asked for when `roles` itself, or `roles.attacker`, isn't a table. A case is adaptive even when the field holds `false`, and the sentence says why.
- `text` holds text that isn't blank. `any_of` holds a list with at least one text and nothing that is blank or not a text, because a blank text appears in every reply. For `cost`, the check only confirms that the three inputs are there and that the reference case exists. A `reference` that isn't a text names no case. An input of an `own` assertion, or one that a judge's question uses, must be there, and may hold anything.

**Validation sets.** The file is a list. Each entry has `id`, `shown` (the text the judge reads) and `verdict`. All problems are on `judge.validation_set`:

- The file isn't a list, or an entry lacks one of the three.
- A verdict isn't one the assertion allows. For `model_graded` those are its `verdicts`. For an `own` assertion scored by a judge they are `pass` and `fail`.
- A verdict the assertion allows never appears in the set.
- When a judge scores more than one selected assertion, each entry also has `assertion`, and every verdict of each must appear. With one judged assertion, `assertion` may be left out. A name with no entry under `assertions` is a problem. Entries for an assertion that isn't selected are ignored.

An empty list is reported once, as an empty set.

- `id`, `shown` and `verdict` are texts that aren't blank. Anything else counts as missing, so a verdict of null, or of `{ "pass": null }`, is never read as one. A verdict is compared as it is written.
- An `assertion` of null is missing. Any other value that isn't the name of an entry under `assertions`, a number or a blank text included, is a name with no entry.
- Entries for an assertion that isn't selected, or that no judge scores, are ignored whole: nothing in them is looked at.
- When no judge scores a selected assertion, or a fault in the definition leaves it unknown who scores one of them, only the list and the three fields are checked, in every entry. When a fault leaves the `verdicts` of one assertion unknown, no verdict is compared with them, and the others are checked as usual.
- One fault in several entries is one finding that names them by id, or by place in the list, from 1, when an entry has no id or shares it with another. Two entries may have the same id. `case` is never set, because an entry isn't a case of the eval.
- Different faults are findings of their own, in this order: one of the three is missing, `assertion` is missing, `assertion` has no entry, the verdict isn't allowed. A verdict that never appears is reported only when no entry has a problem, because that problem may be why.
- The set is checked whatever is wrong with the cases, a private case set included.

**Files that can't be read,** in the sense of CORE-0002. A case file or validation set that isn't valid JSON, can't be opened or is a link that leads outside gives one `definition` problem whose `file` is that file, with no `field` and no `eval`, even when several evals use it. A file the definition names that doesn't exist was reported by CORE-0004 and isn't reported again. A file that the caller found and didn't read counts as one that can't be opened. A path that is only an adapter has to be there and nothing more, so whatever stopped the caller from opening it isn't a problem. These problems come after the project files and before `exceptions.toml`, by path. A path counts as it is written, so `evals/cases.json` and `evals/./cases.json` are two.

**What later stories need from this one:** for each eval, whether its cases could be read, which are selected and how many the file holds, which control covers each, which are adaptive, which fields already have a problem, and whether the validation set it names is there and couldn't be read.

## Acceptance

1. The six cases of the complete example (CLI-0003) are selected, with no findings.
2. A case with two assertions, one of them selected, is selected and scored on that one only.
3. Each row of the table gives exactly one problem on the field given, with a matching test where the same definition and a corrected file give none.
4. A field missing from three cases gives one finding that names all three and has no `case`. Missing from one, it has that `case`.
5. When the field that `planted_text` names is missing and an input names the same field, the only finding is on `planted_text`.
6. An empty selection hides a wrong name in `select.assertions`, but not a wrong id in a control.
7. An adaptive field that is null, or absent from every selected case, asks for no attacker.
8. For a private case set, nothing here is a problem: no id, field or adaptive case can be checked.
9. A validation set for two judged assertions passes with every verdict of both, and gives one problem when one verdict of one of them is missing.
10. A case whose id is the number 7 gives one problem on `cases.file` when it is selected, also when a control or `select.exclude` names `"7"`. A planted value of 7, and a blank one, each give one problem on `planted_text`.
11. No sentence copies a planted text or any other value from a case beyond its id. Ids and names are shown as they are, and the command layer makes them safe to print.

## Not here

Reading a private set. Checking that a named control really plants nothing. Running the judge.
