---
id: CLI-0011
title: Live runs through Cloudflare
status: done
depends_on: [CLI-0010, CLI-0013]
paths:
  - packages/sonometer/src/**
  - packages/sonometer/test/**
  - crates/sonometer-core/src/answer/**
  - crates/sonometer-core/src/budget/**
  - crates/sonometer-core/src/cost/**
  - crates/sonometer-core/src/provider/**
  - crates/sonometer-core/src/records/**
  - crates/sonometer-core/src/repository/**
  - crates/sonometer-core/src/run/**
  - crates/sonometer-core/src/schedule/**
  - README.md
  - crates/sonometer-core/tests/**
  - crates/sonometer-types/**
  - crates/sonometer-wasm/**
---

# Live runs through Cloudflare

## Intent

The Owner sees exactly what a run would do and what it could cost, says yes at their own keyboard, and gets a result. Nobody else can say it for them, and nothing is spent before.

**No session that builds or reviews this story calls a model.** It is built against a stand-in for the provider on the same machine.

## What to build

**`sonometer run <eval> --live [--model <role>=<model>]`.** `--script` doesn't go with it.

**Before anything is sent,** every gap is listed at once, with exit code 2 and nothing spent:

- anything that would stop a dry run
- a role whose provider isn't `cloudflare`, or whose model's id doesn't start with `@cf/`. The same address also takes other companies' models, which Cloudflare bills in another way and may answer from a cache
- no `CLOUDFLARE_ACCOUNT_ID` or no `CLOUDFLARE_API_TOKEN` in the environment
- a budget in US dollars and a role with no price
- continuous integration, which is `CI` set to anything but `false` or nothing
- standard input or standard error that isn't a terminal

**Then it asks.** It prints the eval, the models, the number of trials at most, the estimated cost, the budget in its own unit, with the sentence that the run stops before it is passed, unless a single last call uses more than its text allows, that budget in US dollars at the dearest price when it is in tokens and every price is known, and the date of the oldest price. Beside that stands that some models think before they answer, that nobody says whether the limit on output covers it, and that the run may then spend more than its budget. Then: "Type yes to spend up to <budget>". Anything but `yes` ends it with nothing sent and exit code 2. No flag, variable or file answers for the person.

**Signing in.** The account and the token come from the two environment variables, which are Cloudflare's own names for them. The safer token is one made only for this, with the permissions for Workers AI and no others. `wrangler auth token` gives one that works too, from Wrangler's own sign-in. That one can usually do much more in the account than call models, and the help text says so.

**The call.** One POST to Cloudflare's chat completions address for Workers AI, over HTTPS, to `api.cloudflare.com` only, with redirects refused. The request asks the provider to refuse rather than queue when it is busy. The reply gives the text, the tool calls, why it stopped, the tokens (cached input among them), how much of them was thinking when the provider says so, and the model that answered.

**What each answer means:**

| Answer | What happens |
| --- | --- |
| A reply | It is used, and its tokens are counted by CORE-0011 |
| Too many requests, or out of capacity (429) | The provider didn't take it. The bound is freed. It is tried again after the time the provider gives, else after 5, 10, 20 and 40 seconds, at most four more times. If the fifth try is refused too, or the provider asks for a wait of more than 60 seconds, the run stops. Ctrl-C ends a wait |
| The account's daily allocation is used up (429 with Cloudflare's code 3036) | The run stops |
| The sign-in, the model or the request is refused (401, 403, 404, 405, 410, 413, and 400 with a code that Cloudflare's pages call a refusal), or the account has no credit (402) | The run stops with a sentence that names which |
| An answer from a gateway's cache | The model never saw the question. The run stops |
| A gateway stopped an answer that was made (codes 2005, 2017 and 2030), or a model was broken off (2002, 3007 and 3008), whatever the status | As the next row |
| 120 seconds without a whole answer, a cut connection, any other status, or a reply that can't be read | Nobody can know whether it was charged. The bound stays spent, it isn't tried again, and the trial is incomplete |

An answer of the last kind counts towards the five in a row that stop a run (CORE-0011). Which row an answer belongs to is decided in the core.

**What the person sees while it runs:** the judge's test, each trial as it ends, and what is left of the budget.

## Acceptance

1. Against a stand-in, the complete example with its provider changed gives a live run whose report is the one of the dry run, apart from what says live.
2. Each gap has a test with its sentence, and two gaps give two sentences. In each, the stand-in has received nothing.
3. `y`, `YES`, an empty line and a closed input each end it with nothing sent. `yes` starts it.
4. Each row of the table has a test, with the waits tested without waiting.
5. A 429 followed by a reply spends only the reply. A timeout spends the whole bound and isn't repeated.
6. The token and the account are in no record, report, error or printed line, also when the provider's error repeats them.
7. A stand-in that redirects to another address gets no second request, and that address gets none.
8. The budget holds against a stand-in that reports no tokens at all.
9. A stand-in that names another model stops the run after one call.
10. A stand-in that always answers 429 gets five requests, and then the run stops with nothing spent. One that asks for a wait of an hour gets one.
11. `pnpm verify` has no way to make a live call: the tests give the address of the stand-in through the code and not through a variable or a flag that a person could set.

## Security

- Given a token in the environment, when an adapter is loaded, then the two variables have already been taken out of what it and its child processes can read.
- Given text from a case, a target or an attacker, when it is sent, then it is only ever inside the JSON body, never in an address or a header.
- The confirmation is a guard against accidents, for people and agents. Somebody who can type at the Owner's terminal can answer it, so the rule stays: an agent doesn't start a live run.

## Notes

- Look up Cloudflare's documentation on the day: the address, the error codes, how it reports tokens and the limits for each model change. Workers AI has a limit of calls for each minute, and some models a much lower one. One call at a time with the waits above keeps within most, and a run then only takes longer.
- What only a real call can show: whether replies have the fields that the documentation gives. The Owner's live run is the first to show it. If that run finds a fault, a second one needs a new yes.

## Choices made here

- **Two environment variables and no package.** Cloudflare's own tool would add a large dependency for the same HTTPS call.
- **An unknown outcome is never retried,** because it could be charged twice.

## Not here

Another provider. Several calls at once. A live run in continuous integration, ever.
