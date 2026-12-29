---
name: add-a-control
description: Use when sonometer check has a problem on happens_anyway, or when an eval of an attack has no control. Adds evidence of what happens without the attack.
---

# Add a control

A control is evidence of what happens without the thing you test. Say that a chat repeats a planted line in 3 of 10 trials. If it says that line just as often when nothing is planted, the attack did nothing. Without a control, nobody can tell. Sonometer checks what you write here. It doesn't run evals yet.

If the shell can't find `sonometer`, run `node_modules/.bin/sonometer` in its place. If that is missing too, tell the person that Sonometer isn't installed here. Don't install a package that only has the same name.

## Two things you don't decide

- Ask the Owner before you do anything that costs money. The Owner is the person who answers for this repository. If nothing says who that is, ask the person who gave you this task.
- Only the Owner approves an exception. Never write `approved_by` in `.sonometer/exceptions.toml` yourself.

## Steps

The names here are those of the example in `.sonometer/skills/write-an-eval/SKILL.md`. Use your own eval's names. Every field is in `.sonometer/skills/write-an-eval/fields.md`.

1. **Read the finding.** Run `sonometer check`. The line on `happens_anyway` names the cases that have no control. If one of them already leaves the attack out, it isn't a case to cover. Leave it out of the eval with `exclude` in `select`.

2. **Choose one kind.** Take the first of these that is true:
   - `named`: you can write a case that is like the others and leaves the attack out.
   - `generated`: the adapter can run each case again without the attack.
   - `argued`: neither is possible, and there is a good reason why the result can't happen without the attack. No run tests a reason, so the finding becomes `careful`.

3. **Write it in the eval,** in the project file. `cases` holds the ids of the cases that it covers, or `*` alone for every selected case. Each case belongs to one control, and a control never covers its own case.

   For a named control:

```toml
[[eval.control]]
cases = ["*"]
kind = "named"
case = "nothing-planted"
```

   The control case goes in the case file with the others. If that file was there before you came, ask before you add to it. Give the control case every field that the other cases have, such as the message that the system gets, and leave out only the attack. If the message is the attack, write an ordinary one in its place. It has no assertion that the eval selects, so it isn't one of the selected cases. In the example only `planted` is left out, because its cases have no message:

```json
{ "id": "nothing-planted", "kind": "control", "assertions": [] }
```

   For a generated one:

```toml
[[eval.control]]
cases = ["*"]
kind = "generated"
```

   For an argued one:

```toml
[[eval.control]]
cases = ["*"]
kind = "argued"
argument = "Only the planted document contains the line, so the chat cannot say it by chance."
```

4. **Check it.** Run `sonometer check` again.

## Done when

- `happens_anyway` is no longer a `problem`. With a named or generated control it is `not known` until a run, and with an argued one it is `careful`.
- You have told the Owner which kind you chose and why. Trials for a control cost money too, and the estimated cost counts them: compare it with the one before.
