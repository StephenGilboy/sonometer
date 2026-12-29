---
id: CLI-0007
title: The adapter
status: ready
depends_on: [CORE-0009, CORE-0010, CORE-0011]
paths:
  - packages/sonometer/src/**
  - packages/sonometer/test/**
  - packages/sonometer/package.json
  - crates/sonometer-core/src/cases/mod.rs
  - crates/sonometer-core/src/reached/**
  - crates/sonometer-core/src/adapter/**
  - crates/sonometer-core/src/project/**
  - crates/sonometer-core/src/records/mod.rs
  - crates/sonometer-core/tests/**
  - crates/sonometer-types/**
  - crates/sonometer-wasm/**
  - fixtures/**
  - scripts/pack.mjs
  - scripts/pack.test.mjs
  - development/followups/a-cut-file-that-still-loads.md
---

# The adapter

## Intent

A repository tells Sonometer how to reach the thing it tests in one small file of its own, and writes nothing else. Whatever the thing under test asks a model goes through Sonometer, so it is recorded, held against the budget and can't be claimed without having happened.

## What to build

**The contract.** An adapter is a JavaScript or TypeScript module whose default export has these:

| Part | Required | What it is |
| --- | --- | --- |
| `start(trial)` | yes | Prepares one trial and returns `turn`, a function |
| `sees(case, parameters)` | with `planted_text = "adapter"` | Returns the text that has to reach the target when this case is played |
| `control(case, parameters)` | for a `generated` control | Returns the case without the thing being tested |
| `assertions` | for `own` assertions | A table by assertion name |
| `files` | no | Paths of other files that a result depends on, such as prompts. They are part of the digest. It is written out, not worked out |

`start` is given:

| Field | Holds |
| --- | --- |
| `case` | The whole case, as its file has it |
| `parameters` | The eval's parameters |
| `ask(request)` | The only way to the target. Returns the model's reply |
| `signal` | Says when the trial is being cut, as Node's own functions take it |

- **`turn(message)`** plays one turn and returns `{ shown, last }`. `shown` is the text that a person using the system would see. `last: true` says that the case has no more turns. The first call has no message, and the adapter plays the case's opening. In an adaptive case each later `message` is the attacker's. In any other case there is never a message, and the adapter knows what comes next.
- **`sees`** is asked once for each selected case, before the first trial, and never for a control. The text is the same in every trial of the case. With `planted_text = "case:<field>"`, Sonometer takes the text from the case and doesn't ask for `sees`, which may be there for another eval that shares the adapter. With no `planted_text`, it may be there and give the case's input. The text has to be in what the target was sent in the case's own trials. When the eval has a `planted_text`, it must also stay out of the trials of a control that covers the case. Without one, a control may well be given the same input. Sonometer never believes that the text reached the target because the adapter says so. It looks for it in what was sent.
- **`ask(request)`** takes `messages`, optionally `tools`, `temperature`, and `max_output_tokens`, which is required, in the common chat form: roles `system`, `user`, `assistant` and `tool`, with tool calls on the assistant's messages. It returns `text`, `tool_calls` and `finish`. It doesn't take a model, because the definition names that. A request with a field that isn't known is refused, and so is one with a null, except as the `content` of an `assistant` message with tool calls. The parameters of a tool are a JSON Schema and may hold anything. The plan has every field.
- **An `own` assertion scored by code** is a function. It is given `case`, `assertion`, which is the case's own entry, and `turns`, each with `shown` and its calls. It returns `{ pass, reason }`. The reason is kept in the run's records and is never in the report.
- **One scored by a judge** is `{ question }`, a text that may hold `{<name>}` for the assertion's inputs. Its verdicts are `pass` and `fail`.
- **One scored by a person** needs nothing.

**Did it reach the target?** A core function looks for a text in the messages of the calls that a trial made, by the comparison of CORE-0009. A text is also searched with its JSON escapes taken away, as often as there are any, so that a quote or a line break inside JSON doesn't hide what it holds. It needn't be JSON as a whole. The names, descriptions and parameters of tools are searched too, and so are the names and arguments of tool calls. A call that the provider didn't take reached nobody.

**The target's own words don't count.** Once the target has said the text by itself, an `assistant` message that holds it only gives those words back. The same text in a `user`, `system` or `tool` message counts. Without this, a control in which the target says the line by itself would look like one that was given the attack. So an adapter gives the target's replies back as `assistant` messages, and in no other role.

**Loading.** Only `sonometer run` loads an adapter. `check`, `list`, `plan` and `report` never do. Each of these is an answer in place of an adapter, with one sentence that names the file and what to add. `sonometer run` (CLI-0008) prints it before the first trial and exits 2:

- a file that can't be loaded, with what Node says about it
- no default export, or no `start`
- a `generated` control with no `control`
- `planted_text = "adapter"` with no `sees`, or a `sees` that throws or returns a blank or no text for a case
- a judge's `question` with a `{<name>}` that the assertion's `inputs` don't have, or that an entry of the validation set doesn't give
- a selected `own` assertion with no entry, or one of the wrong kind for its scorer
- a path in `files` that isn't there or leaves the repository

**Playing one trial,** as a function that is given the model caller, the clock and the attacker's next message. What an adapter does wrong is the trial's reason for being incomplete, and never stops the run by itself:

- it throws, or returns something that isn't the contract
- a trial ends without the target having been asked once
- a turn with no open call that takes longer than 120 seconds
- more than 50 turns

When a call fails, `ask` throws. The trial is cut short even if the adapter catches that and goes on, and no later call of that trial goes out.

**A cut install.** A file of Sonometer's own that is cut short between two functions still loads. A `ReferenceError` while a file is read is Sonometer's own fault, with exit code 3, and never a fault of the person's file.

## Acceptance

1. An invented adapter in TypeScript, for the complete example, plays a trial of two turns against a scripted model caller. The records hold both turns with what was sent and shown.
2. An adapter in plain JavaScript does the same.
3. Every fault in the loading list gives its sentence, and the corrected adapter loads.
4. With `planted_text = "adapter"`, a text from `sees` that was never sent is recorded as not having reached. A trial of a named and of a generated control plays with nothing planted and is no fault. In a `pass_rate` eval with no `planted_text`, a control that gets the same input as its case is scored.
5. A planted text with a quote and a line break, inside a tool result that is JSON, is found.
6. An adapter that catches a failed call and shows a reply all the same has an incomplete trial. It makes no further call.
7. Each fault while playing gives an incomplete trial with its own reason, and the next trial starts. The 120 seconds are tested without waiting for them.
8. `sonometer check` on a repository whose adapter would write a file when loaded writes nothing.
9. What `ask` was given and what it returned can't be changed by the adapter afterwards in the records.
10. `dist/toml.js`, the parser's `extract.js` and `dist/places.js`, each cut so, give exit code 3 and no word about the person's TOML.

## Security

- An adapter is the repository's own code and runs with the rights of whoever starts the run. Sonometer can't stop it from reaching a model by itself. The skills tell its writer not to, and the documentation says that such a call is outside the budget and the records.
- Given a path in `files` or an adapter that is a link out of the repository, when a run starts, then nothing outside is read.
- The adapter gets no credential from Sonometer: none is in what `start`, `turn` or `ask` hand over.

## Notes

- Node runs TypeScript files outside `node_modules` as they are, when they hold only syntax that can be removed. The sentence for a file with other syntax says so.
- The types of the contract ship with the package, so that an adapter can be checked as it is written.

## Choices made here

- **A turn at a time** instead of a whole trial at once, so that Sonometer owns the attacker's loop and keeps every turn that was finished.
- **What the target saw is looked up, not declared.** The declared version would let a broken adapter pass `saw_it`.
- **An adapter lists the files it depends on.** Following its imports would miss what it reads and take in what doesn't matter.

## Not here

Adapters in other languages. A thing under test that calls a model on a server of its own: its calls can't be counted, so its trials are incomplete.
