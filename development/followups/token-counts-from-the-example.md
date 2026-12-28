# Token counts that come from the example

**For:** whoever next changes the skill `write-an-eval`.

All three sessions of the cold-agent test wrote `input_tokens = 2400` and `output_tokens = 300`, which are the numbers of the example in the skill. Each told the person that this was its own estimate or guess. Nothing in their repository gave a number, and nothing they ran worked one out.

`sonometer check` can't see this, and works out the estimated cost from these two numbers. So a person gets a cost that belongs to an invented chat, and a sentence that says somebody estimated it.

Two sentences already speak against it, and all three sessions had read both. `write-an-eval` says to estimate the two counts, at about four characters to a token. `plan-cases` says that its numbers are those of the example, and to use your own eval's. The counts were copied all the same, so one more sentence that says not to copy is the weaker way to mend it.

Safer ways, which can go together:

- Show beside the example's counts how they were worked out, from texts of a given length, so that the working is what gets copied.
- Say what to do when nothing in the repository gives a number: write that the count isn't known from anything here, and where the one in the file comes from.

`plan-cases` repeats the example's 2,700 tokens for a trial, so whoever changes the example changes that too.

A new cold-agent test after that needs Stephen's approval again. It would show more with a task that is less like the example.
