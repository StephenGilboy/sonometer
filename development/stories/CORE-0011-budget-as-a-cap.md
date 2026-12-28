---
id: CORE-0011
title: The budget as a cap
status: ready
depends_on: [CORE-0007]
paths:
  - crates/sonometer-core/src/budget/**
  - crates/sonometer-core/tests/budget*
  - crates/sonometer-core/src/repository/**
  - crates/sonometer-core/tests/sonometer_toml/**
---

# The budget as a cap

## Intent

A run stops before it spends more than its budget. The Owner says yes to a number, so the number has to hold even when a model reports nothing, reports nonsense or never answers. Only a single call that uses more than its text allows can pass it, and that ends the run.

## What to build

A small state in the core that is asked before each call and told after it. Every call of a run goes through it: target, attacker, judge, judge validation, controls and reference cases.

**The bound of a call** is the most it could use: one token for each byte of the request as it is sent, plus the request's limit on output tokens. A token stands for at least one byte of text, so the real figure is expected to be far smaller. It isn't certain, because a provider puts text of its own around the messages. The last row of the table below is for when it isn't. In a budget of US dollars, the bound is those two numbers at the role's prices per million, and the input is held at the dearer of the ordinary and the cached price.

**Before a call.** If the bound fits in what is left, it is held and the call may go. If it doesn't, or it is too large to count, the call is refused, and so is every later call of the run, smaller ones too. Otherwise the run would end with whichever cases happen to be cheap.

**After a call:**

| What came back | What stays spent |
| --- | --- |
| Reported tokens that can be believed | What was reported |
| None, zero input tokens, a number that isn't whole or is below zero, a total that isn't the sum of the two, or more cached input than input | The whole bound |
| No answer, an error, or a cut connection | The whole bound |
| The provider said that it didn't take the call (CLI-0011) | Nothing |
| More than the bound | What was reported when it can be believed, and otherwise the whole bound. The run stops with that as its reason |

A report without a total is believed when the rest is. One that doesn't mention cached input is too, and its cached figure is not recorded. All its input then stays spent at the dearer of the two prices.

**What is more than the bound.** A believed report is when it costs more than was held, in the unit of the budget. One that can't be believed is asked in tokens, and is when any of these is true:

1. The input, or its cached part, is more than the bytes of the request.
2. The output is more than the limit.
3. The total is more than the bytes and the limit together.
4. The input is above zero, and the total is more than that input and the limit together.
5. The output is zero or more, and the total is more than that output and the bytes together.
6. The cached part is above an input of zero or more, and the two together are more than the bytes, as from a provider that counts cached input beside the input.

A comparison that needs a missing number is left out. Only here, text that reads as a JSON number counts as that number, and anything else that isn't a number is missing.

Only believed figures are recorded as a call's tokens. Otherwise they are not recorded, and the bound that was held is recorded beside them.

**Five calls in a row without an answer** stop the run, whatever their role, because each one spends its whole bound and shows nothing. A call that the provider didn't take isn't counted.

**Actual cost** is worked out from recorded tokens and the prices in `sonometer.toml` when somebody asks, never stored. Cached input tokens cost `cached_input_per_million` when the price has one, and the ordinary price otherwise. When a report doesn't mention cached input, all its input costs the ordinary price, and the answer says how many calls that could matter for. A price whose `cached_input_per_million` has a fault can't be used. If one call's tokens or one price is missing, the cost is not recorded, and the answer may say "at least" with the sum of the rest.

A budget in US dollars needs a price for every role that the run uses. Without one the run can't start, and the sentence names the model. Neither can it with two models for one role, or with a budget too large to count. A call in a role that wasn't named at the start is refused, and the run stops.

## Acceptance

1. A budget of 100 with a bound of 60 lets one call go. A second of 60 is refused. So is a third of 1.
2. After the first call reports 20, a second of 60 goes.
3. Each row of the table has a test, and each kind of unbelievable report has its own.
4. Property test: for any order of calls whose real use is within their bounds, the real use never passes the budget, whatever was reported as missing or wrong. A report that is lower than the truth is out of reach, and so is a use above the bound that the report doesn't show. The test says so.
5. A call that used more than its bound stops the run, and no later call goes.
6. Five failed calls in a row stop the run. Four, then an answer, then four more don't.
7. The bound counts bytes and not letters: a request of 10 letters that take 3 bytes each is bound at 30, plus its output.
8. A budget of 0.01 dollars holds to the same rules, with no rounding that lets a call through.
9. The same calls cost the same whatever order they came in. One with no recorded tokens makes the cost not recorded, never lower.

## Notes

- The bound is generous on purpose, by about four times for English text. A budget therefore needs room for the bound of the last call above what the trials should use. CLI-0012 says so to whoever writes a budget.
- Money is summed in a form that doesn't drift. It is counted in whole numbers of 10^-18 dollars. Prices are rounded up to 12 decimals and a budget down to 18.

## Not here

Asking for approval of the cost (CLI-0011). What happens to the trials that didn't run (CORE-0012).
