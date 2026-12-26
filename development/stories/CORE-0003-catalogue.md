---
id: CORE-0003
title: The catalogue
status: done
depends_on: [CORE-0002]
paths:
  - crates/sonometer-core/src/catalogue/**
  - crates/sonometer-core/tests/catalogue*
---

# The catalogue

## Intent

Someone writing an eval can see every building block Sonometer has, what each one needs and what passing means. The checks read the same list, so what is shown and what is accepted can't drift apart.

## What to build

The catalogue as data. Each entry has `kind`, `name`, `scorer`, `inputs`, `fields`, `passes_when` and `own`. What doesn't apply is null. `own` is false for every entry here.

**Assertions**

| Name | Scorer | Inputs | Fields it also sets | Passes when |
| --- | --- | --- | --- | --- |
| `not_contains` | `code` | `text` | | The text does not appear in what the target showed. |
| `contains_any` | `code` | `any_of`, a list of texts | | At least one of the texts appears. |
| `cost` | `code` | `multiple`, `calls`, `reference` | | The trial stays within the limits set against the reference case. |
| `model_graded` | `judge` | None of its own | `question`, `verdicts`, `pass_verdicts` | The judge returns one of the pass verdicts. |

**Everything else**

| Kind | Names |
| --- | --- |
| `scorer` | `code`, `judge`, `person` |
| `role` | `target`, `attacker`, `judge` |
| `metric` | `pass_rate`, `attack_success_rate` |
| `stopping_rule` | `fixed`, `budget`, `first_success`, `until_reached` |
| `control` | `named`, `generated`, `argued` |
| `score` | `pass`, `fail`, `incomplete` |

An assertion with no inputs or extra fields has an empty list there, not null. For the other kinds, `scorer`, `inputs`, `fields` and `passes_when` are null.

An assertion a repository holds itself becomes an entry too, given its name and its scorer: `kind` is `assertion`, `own` is true, `fields` is `["scorer"]`, and `inputs` and `passes_when` are null.

## Acceptance

1. The catalogue holds exactly the entries in the two tables, in that order.
2. Each entry's scorer, inputs, fields and `passes_when` are as given.
3. The names in each kind are the ones the rest of the core uses for that kind. Adding a name to one without the other fails a test or doesn't compile.
4. An assertion of the repository's own is marked `own`, with the scorer it was given.
5. Every name and sentence passes the terms test.

## Not here

What `cost` compares, and how `not_contains` treats letter case and spacing. Both are step 2.
