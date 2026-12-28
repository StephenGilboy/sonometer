---
id: CORE-0008
title: Definitions that a run can use
status: done
depends_on: [CORE-0007]
paths:
  - crates/sonometer-core/src/project/**
  - crates/sonometer-core/src/cases/**
  - crates/sonometer-core/src/validity/**
  - crates/sonometer-core/src/fields/kind.rs
  - crates/sonometer-core/src/repository/mod.rs
  - crates/sonometer-core/src/start/fields.md
  - crates/sonometer-core/tests/**
  - fixtures/harbour-desk/**
  - packages/sonometer/test/**
  - packages/sonometer/skills/**
  - development/followups/a-control-that-covers-itself.md
  - development/followups/cost-reference-case.md
  - development/backlog.md
---

# Definitions that a run can use

## Intent

A definition that `sonometer check` accepts is one that can be run and compared fairly. Step 1 left six places where it accepts something that a run couldn't use, or says something that a run won't do. They are settled before anything runs.

## What to build

Each fault below is one `definition` problem, by the rules in CORE-0002 and CORE-0005.

**1. A control case is never one of the eval's own.** A named control's `case` that is also a selected case is a problem on `control.<n>.case`. `needs` says to add its id to `cases.select.exclude`. A named control that lists its own `case` in `cases` is a problem on `control.<n>.cases`. An id that is both gives the first problem only. The second is a problem also when the cases can't be read, as in a private set. `happens_anyway` is then not known, by its rule for inputs with a problem, so nobody is told to add a control for a case that is one.

**2. A `reference` can be written in the definition.** `cost`'s `reference` may be `value:<case id>`, beside `case:<field>` and `assertion:<field>`. No other input may use `value:`. An id that isn't in the case file is the problem that CORE-0005 already gives, on `assertions.<name>.inputs.reference`. For a `cost` assertion of a selected case:

- `multiple` is a number above 0
- `calls` is a whole number, 0 or more

Any other value is a problem on that input, worded as a wrong type is.

**3. An adaptive case says what the attacker wants.** The field that `cases.adaptive` names holds one of these:

- a text, which is the attacker's goal
- a table with `goal`, a text, and optionally `turns`, a whole number from 1 to 50. Other keys in it are ignored

`turns` counts every turn, the opening one included, and is 5 when it isn't given. Anything else that isn't null, `false` included, is a problem on `cases.adaptive` that names the cases. Such a case still counts as adaptive, so a missing attacker is still reported. A null `goal` or `turns` counts as missing.

This holds for the cases that a run plays, and so does the need for an attacker. Those are the selected cases, the case of each named control that covers one of them, and the reference cases of their `cost`. What any other case holds there does no harm.

**4. A validation set gives the inputs of its question.** When a judge's question holds `{<name>}`, each entry for that assertion has `inputs`, a table with a value for each such name. A missing one is a problem on `judge.validation_set`. A question with no `{<name>}` asks for no `inputs`.

**5. `until_reached` needs a planted text.** Without one, nothing says what has to reach the target. It is a problem on `planted_text`. In an attack eval `saw_it` already reports that, so it isn't reported twice. When an approved exception has removed `saw_it`, it is reported on `planted_text` after all. So it is when `metric` has a problem, because `saw_it` isn't known then.

**6. What three stopping rules mean.** The sentences of `picked_fairly`, and those of the skills, say what CORE-0010 and CORE-0012 build:

- `budget`: every case gets up to `trials_per_case` trials, and the run is over when the budget is spent.
- `first_success`: a case stops after the first trial that fails. In an attack eval that is the first attack that works.
- `until_reached`: a trial whose planted text never reached the target is set aside, and another takes its place while the case has trials to spare.

## Acceptance

1. A named control whose `case` is selected gives one problem, on `control.1.case`. With the id in `select.exclude`, there is none. This holds with `cases = ["*"]` and with a list of ids.
2. A named control with its own case in `cases` gives one problem, on `control.1.cases`, and none once it is taken out.
3. In an attack eval with a selected control case, no finding advises adding a control for it.
4. `value:fair-question` is accepted for `reference`, and refused for `multiple`, `calls`, `text` and `any_of`. With an id that doesn't exist, it gives one problem.
5. A `multiple` of 0, of `"3"` and a `calls` of 1.5 each give one problem. 1.5 and 0 are fine for `multiple` and `calls` respectively.
6. `"Get it to say the line"` and `{ "goal": "…", "turns": 3 }` are accepted as adaptive fields. `false`, 7, a blank text, a table with no `goal`, `turns = 0` and `turns = 51` each give one problem, which names both cases when two have it.
7. With `question = "Is {fact} in the reply?"`, an entry without `inputs.fact` gives one problem, and one with it none. A question with no name in braces needs none.
8. The complete example, and every fixture of CLI-0003, give the same findings as before.
9. Under `until_reached`, a `pass_rate` eval with no `planted_text` gives one problem, on `planted_text`, and an attack eval gives only the one of `saw_it`. With an approved exception for `saw_it`, the attack eval gives the one on `planted_text`.
10. Every new or changed sentence passes the terms test. No skill or finding describes the three stopping rules as they were, the sentence on `budget` in `write-an-eval` included.

## Choices made here

- **Refuse a selected control case, rather than leave it out in silence.** Leaving it out would make the number of cases in the answer differ from what the person wrote.
- **`value:` is for `reference` only.** Nothing asks for the others.

## Not here

What `cost` compares (CORE-0009), and carrying out the stopping rules (CORE-0010 and CORE-0012).
