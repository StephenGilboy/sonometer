# Token counts that come from the example

**For:** whoever next changes the skill `write-an-eval`.

All three sessions of the cold-agent test wrote `input_tokens = 2400` and `output_tokens = 300`, which are the numbers of the example in the skill. Each told the person that this was its own estimate or guess. Nothing in their repository gave a number, and nothing they ran worked one out.

`sonometer check` can't see this, and works out the estimated cost from these two numbers. So a person gets a cost that belongs to an invented chat, and a sentence that says somebody estimated it.

The skill says to use the example's shape and never its names, prices or requirement. It doesn't mention its numbers. Two ways to mend it, which can go together:

- Say that the token counts, the trials and the budget of the example aren't for copying either, and what to do when nothing in the repository gives a number: say where the number comes from.
- Leave the example's token counts out of what can be copied as it stands, for example with a comment beside them on how they were worked out.

A new cold-agent test after that needs Stephen's approval again. It would show more with a task that is less like the example.
