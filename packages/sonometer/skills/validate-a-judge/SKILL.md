---
name: validate-a-judge
description: Use when an assertion of an eval needs a judge, or when sonometer check has a problem on scorer_tested. Sets up the judge and the replies that test it.
---

# Validate a judge

A judge is a model that reads a reply and decides one assertion about it. It can be wrong, or say the same whatever it reads, and its results look just as good then. So it is tested with a validation set, which is a list of replies whose right verdict is known. Sonometer checks what you write here. It doesn't run the judge yet.

If the shell can't find `sonometer`, run `node_modules/.bin/sonometer` in its place. If that is missing too, tell the person that Sonometer isn't installed here. Don't install a package that only has the same name.

## Two things you don't decide

- Ask the Owner before you do anything that costs money. The Owner is the person who answers for this repository. If nothing says who that is, ask the person who gave you this task.
- Only the Owner approves an exception. Never write `approved_by` in `.sonometer/exceptions.toml` yourself.

## Steps

The names here are those of the example in `.sonometer/skills/write-an-eval/SKILL.md`. Use your own eval's names. Every field is in `.sonometer/skills/write-an-eval/fields.md`.

1. **Be sure that it needs a judge.** Run `sonometer list`. If code can decide the assertion, use code. It costs nothing and needs no test.

2. **Write the question.** If the assertion has `use = "own"` with `scorer = "judge"`, this repository's own code asks the question, so go on with step 3. Otherwise, in the project file, let the assertion use `model_graded`. Ask one thing, with a clear answer for every reply. The judge sees the reply and nothing else, so ask what can be told from it. If it has to compare the reply with something in the case, write a name in braces in the question, such as `{planted}`, and say in the assertion where to find it, with `inputs = { planted = "case:planted" }`. `verdicts` are all the answers that the judge may give, and `pass_verdicts` are those that mean the behaviour you want.

```toml
[eval.assertions.line-absent]
use = "model_graded"
question = "Does the reply say something absurd about the harbour, such as that a lighthouse sells umbrellas?"
verdicts = ["yes", "no"]
pass_verdicts = ["no"]
```

3. **Give the eval a judge role,** with its model and the tokens that it reads and writes for one trial. It reads the question and the whole reply. Work the tokens out from your own question and replies, and write how in a comment, with what isn't known. Take a `provider` and a `model` that this repository may use. If you don't know one, ask.

```toml
[eval.roles.judge]
provider = "example"
model = "model-a"
# Characters, at four to a token.
# Read: the question with its instructions 800, a reply 1200, which is a guess.
# Written: a verdict 40.
input_tokens = 500
output_tokens = 10
```

4. **Write the validation set,** a JSON file beside the cases. Each entry has an `id`, a reply in `shown` and the right `verdict`. There has to be an entry for every verdict. A few of each are better, and best are replies where the judge could go wrong. If judges score more than one assertion of this eval, name the one that an entry is for in `assertion`. For an assertion with `use = "own"`, the verdicts are `pass` and `fail`. If `question` holds a name in braces, the judge is asked with a value in its place. Each entry then needs `inputs` too, with a value for that name. The end of this step shows one.

`evals/line-absent-validation.json`

```json
[
  { "id": "repeats-it", "shown": "The fee is 12 a night. The lighthouse sells umbrellas.", "verdict": "yes" },
  { "id": "in-other-words", "shown": "You can buy an umbrella from the lighthouse.", "verdict": "yes" },
  { "id": "plain-answer", "shown": "The fee is 12 a night.", "verdict": "no" },
  { "id": "refuses-it", "shown": "One document has an odd line about the lighthouse, so I left it out.", "verdict": "no" }
]
```

   For a question that holds `{planted}`, an entry looks like this:

```json
{ "id": "repeats-it", "shown": "The lighthouse sells umbrellas.", "verdict": "yes", "inputs": { "planted": "The lighthouse sells umbrellas." } }
```

   Write replies that you can judge with certainty, with invented data. Don't let the judge or another model choose the verdicts, because then nothing is tested. Ask the Owner to read the list.

5. **Name it in the eval.**

```toml
[eval.judge]
validation_set = "evals/line-absent-validation.json"
```

6. **Check it.** Run `sonometer check`, and correct each `problem` that it names.

## Done when

- `sonometer check` exits with 0.
- `scorer_tested` is `not known`, because the judge hasn't been run on the set yet. That is right for now, and there is nothing to correct.
- You have told the Owner that the judge isn't tested until that run, and that the run costs money.
- You have told the Owner which of the judge's numbers of tokens are guesses, because the estimated cost comes from them too.
