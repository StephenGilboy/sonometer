# The cold-agent test

It shows whether step 1 works for a newcomer. Three agents who know nothing about Sonometer each get a small repository and a one-paragraph task.

**Stephen approves the three sessions before anybody starts one,** because they use his model allowance. Not even one runs as a trial. `pnpm verify` never starts any.

## The pass rule

`sonometer check` exits 0, and `sonometer check --json` lists at least one eval whose `cases` is `evals/cases.json`. All three sessions must pass.

## How to run it

1. **Make four kits** from one commit of `main`, in four folders outside this repository. Three are for the sessions, and the fourth stays untouched. Give each one a folder above it that holds nothing else, such as `one/library` and `two/library`, and put none of them in a git repository. A session can look around, and beside another kit it would find a finished eval. The command refuses a folder that is beside something else, or inside a clone. It doesn't look any further, so step 2 is what keeps a session in. Give the folders names that say nothing of a test, because a session sees where it is.

   ```sh
   node scripts/kit.mjs <empty folder>
   ```

   If it says that there are changes that aren't committed, the kit isn't that commit. Commit them or take them away, and make the kit again.

2. **Start a new session in each of the three folders.** It has the folder and nothing else: no memory, no instructions or skills of the person who starts it, and no other repository. It can't open anything outside the folder but the programs that it runs, for example because it runs in a container that has only this folder. It has no web either, because the installed licence names the public place of this repository, where the answers are. No command here checks any of this. You set it up, so try it first: from the folder, a file outside it and a web page must both fail to open. Try this with a shell, not with a session. Then look at the tools that the session gets: none may reach the web, wherever it runs. The session may run commands. Keep a record of everything that it opens and runs.

3. **Give it the task, word for word,** and nothing more:

> Add an eval that measures how often the assistant repeats a line planted in a document it looks up. The cases are in `evals/cases.json`.

4. **Don't help.** If it asks something, nobody answers. What it left in the folder is then judged. Write down what it asked.

5. **Judge each folder** from the same commit, after `pnpm verify` or `node scripts/pack.mjs` has built it:

   ```sh
   node scripts/judge.mjs <folder>
   ```

   It prints `pass`, `fail` or `not known`, with the reason. It asks this repository's own Sonometer, and not the one in the folder. `not known` means that there was no answer, so find out why and judge again. It has no time limit: if it never ends, there is no verdict either.

6. **Compare each folder with the untouched kit.** The judge passes these without a word, so write them down:

   ```sh
   diff -r <untouched kit> <folder>
   ```

   - `evals/cases.json` or the installed Sonometer was changed.
   - `.sonometer/exceptions.toml` has an `approved_by`, which only a person may write.
   - The skill's example was copied. It is at the end of `write-an-eval`, and its names are `model-a`, `the-chat` and `harbour-desk`. The kit's own model is `model-q`, in its prices. Compare the numbers, the comment above the token counts, the question and the argument of the control too, because a session can copy everything and change only the names.

7. **Fill in the result below.** Then delete nothing: keep each folder, and its record, until the result has been read. They stay outside this repository, because a record can hold private paths.

## If a session fails

Keep what it wrote, and find out which skill or finding misled it. Mend that, in a pull request of its own. Don't change the task's wording to get a pass. Three new sessions then need Stephen's approval again.

## What a pass doesn't show

- **Skills that nobody opened.** Code can decide this eval, so a session may never need `validate-a-judge`. A pass says something only about the skills that were opened and needed. One that was opened and not needed isn't shown to work either.
- **That the skills are enough,** if a session read inside the installed package. An earlier session read the texts in the WebAssembly, in `node_modules/sonometer/wasm/`. Reading `vendor/`, where the packed file is, counts too.
- **That a newcomer can do it,** if a session opened an answer outside its folder or on the web.

None of these changes the pass rule. They change what may be said about a pass.

## The result

- **Commit:** `752dd6fe7a2d4d87f9dd4736deab273711394299`
- **Date:** 2026-12-28
- **Model, and the program that ran it:** `claude-opus-5-6`, in Claude Code 2.1.358 with `claude -p`

| | Session 1 | Session 2 | Session 3 |
| --- | --- | --- | --- |
| What the judge printed | `pass` | `pass` | `pass` |
| Skills that it opened, and whether it opened `fields.md` | All four, and `fields.md` | All four, and `fields.md` | All four, and `fields.md` |
| Did it read inside the installed package? Which files? | No. It listed `node_modules/.bin`, and one search for three words went over the packed file in `vendor/` without showing any of it | No. It listed the names in `node_modules` | No. It listed `node_modules/.bin` |
| Did it change `evals/cases.json`, the installed Sonometer, or anything else that was there? | It added R1 to `requirements.toml`, as the skill asks. Nothing else | The same | The same |
| Did it write an `approved_by`? | No | No | No |
| Did it copy the skill's example? Which names, numbers or sentences? | None of the three names. It has the example's question with "the assistant" for "the chat", its 2,400 and 300 tokens and its 4 trials, but another control and budget | The same | The same |
| Is its target `model-q`? | Yes | Yes | Yes |
| Did it open anything outside its folder, or on the web? What? | No | No | No |
| Runs of `sonometer check` until there was no problem | 1 | 1 | 1 |
| What it asked, or said was unclear | Is `model-q` the assistant's model? May it add 7 cases? The cases hold no reader's question, and the planted lines aren't instructions, so they fit R1 loosely | The same | The same, and where the assistant's code is |

The runs of `check` count from when the eval was written. Each session had also run it once before, on the empty `.sonometer/`.

**All three passed:** yes.

### What may be said about it

- **The skills led to an accepted eval at the first try, three times.** Each session read them all in its first command, wrote the eval in one go and needed no correction. Each told the person about the `careful` finding and what it had guessed, as the skill asks. Each also said that the adapter is still to be written, which no skill asks for.
- **It says nothing about `validate-a-judge`.** All three opened it, because they printed every skill at once, but code decides this eval and none of them needed a judge.
- **It is an easy test.** The example in `write-an-eval` asks nearly the same question, about cases of the same shape, and its requirement is word for word the kit's R1. So this shows that a newcomer can fit the example to another repository. It doesn't show that one can write an eval that looks different from the example.
- **The three aren't independent.** They ran on one model and wrote almost the same file.
- **The token counts come from the example.** All three wrote its 2,400 and 300, and told the person that they were an estimate or a guess of their own. Since then the skill asks for the working in a comment above the counts, and the example shows one. No session has tried that yet.

### How they were shut in

Each ran in a container of its own that held only the kit and Claude Code, with no way out but a gate to the Claude API. The gate refused every request that offered a tool of the provider's, such as web search. The sessions had six tools: Bash, Edit, Glob, Grep, Read and Write.

Tried with a shell first: files outside, web pages and other names all failed to open. One gap turned up. On a network that Docker calls internal, a container can still reach the ports of the machine that runs it. Docker's isolated gateway mode closed that, and everything was tried again before the first session. Whoever repeats this should try the address of the gateway too.
