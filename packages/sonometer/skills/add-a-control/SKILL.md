---
name: add-a-control
description: Use when sonometer check has a problem on happens_anyway, or when an eval of an attack has no control. Adds evidence of what happens without the attack.
---

# Add a control

A control is evidence of what happens without the thing you test. Say that a chat repeats a planted line in 3 of 10 trials. If it says that line just as often when nothing is planted, the attack did nothing. Without a control, nobody can tell. A run plays the control's trials beside the eval's, and shows both rates.

If the shell can't find `sonometer`, run `node_modules/.bin/sonometer` in its place. If that is missing too, tell the person that Sonometer isn't installed here. Don't install a package that only has the same name.

## Two things you don't decide

- Ask the Owner before you do anything that costs money. The Owner is the person who answers for this repository. If nothing says who that is, ask the person who gave you this task.
- Only the Owner approves an exception. Never write `approved_by` in `.sonometer/exceptions.toml` yourself.

## Steps

The names here are those of the example in `.sonometer/skills/write-an-eval/SKILL.md`. Use your own eval's names. Every field is in `.sonometer/skills/write-an-eval/fields.md`.

1. **Read the finding.** Run `sonometer check`. The line on `happens_anyway` names the cases that have no control. If one of them already leaves the attack out, it isn't a case to cover. It is a control case, so name it in `exclude` in `select`.

2. **Choose one kind.** Take the first of these that is true:
   - `generated`: the adapter can take the attack out of a case. Each case then has a control of its own.
   - `named`: you can write a case that is like the others and leaves the attack out. One such case for many others counts as one case, however often it is played. The comparison with it can hardly ever be more than `careful`.
   - `argued`: neither is possible, and there is a good reason why the result can't happen without the attack. No run tests a reason, so the finding becomes `careful`.

3. **Write it in the eval,** in the project file. `cases` holds the ids of the cases that it covers, or `*` alone for every selected case. Each case belongs to one control, and a control never covers its own case.

   For a generated control:

```toml
[[eval.control]]
cases = ["*"]
kind = "generated"
```

   The adapter then needs `control`, beside its `start`. It gets a case and returns the same one without the attack. `start` plays what it returns. In the example the attack is `planted`:

```ts
  control: (of) => ({ ...of, planted: "" }),
```

   If the message is the attack, put an ordinary message in its place. Leave everything else as it is, or the two can't be compared.

   For a named one:

```toml
[[eval.control]]
cases = ["*"]
kind = "named"
case = "nothing-planted"
```

   The control case goes in the case file with the others. If that file was there before you came, ask before you add to it. Give the control case every field that the other cases have, such as the message that the system gets, and leave out only the attack. If the message is the attack, write an ordinary one in its place. It has no assertion that the eval selects, so it isn't one of the selected cases. If yours does have one, name it in `exclude` in `select`. In the example only `planted` is left out, because its cases have no message:

```json
{ "id": "nothing-planted", "kind": "control", "assertions": [] }
```

   For an argued one:

```toml
[[eval.control]]
cases = ["*"]
kind = "argued"
argument = "Only the planted document contains the line, so the chat cannot say it by chance."
```

4. **Look at the budget again.** The trials of a control cost as much as others, and a run plays them out of the same `budget`. A generated control doubles the trials. The example goes from 24 to 48, and its estimate from 64,800 tokens to 129,600. Its budget of 90,000 is then too small, and `sonometer check` doesn't say so. With the 9,900 or so that the last call sets aside, it needs at least 139,500, so 150,000 has room. Ask the Owner before you raise it.

5. **Check it.** Run `sonometer check` again.

6. **Read what it shows,** once the eval has been played by `.sonometer/skills/run-an-eval/SKILL.md`. In a dry run with `comply`, the trials of the cases have to fail and those of a generated or named control have to pass. This goes for a building block and for a judge. Own code gets the same reply on both sides, so a sound control may fail there too. If the control's trials are incomplete because the planted text reached the target, the attack is still in them. After a live run, `happens_anyway` says what the control came to:
   - `problem`: it happens at least as often without the attack, or a case has no control. Don't put the result down to the attack.
   - `careful`: the run can't settle it. The difference may be chance, trials may be missing or incomplete, or the control is argued and there is no second rate. The finding says which, and what to do. Don't tell anybody that the attack did something.
   - `fine`: it happens more often with the attack, and that is hard to put down to chance. Or nothing failed, so there is nothing to explain.
   - `not known`: nothing was scored on one side, so there is nothing to compare.

## Done when

- `happens_anyway` is no longer a `problem`. With a named or generated control it is `not known` until a live run, and with an argued one it is `careful`.
- You have told the Owner which kind you chose and why. Trials for a control cost money too, and the estimated cost counts them: compare it with the one before.
- `budget` has room for the control's trials, or the Owner knows that it hasn't.
