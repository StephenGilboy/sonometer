import assert from "node:assert/strict";
import { test } from "node:test";
import { replacedWords } from "./terms.ts";

test("a replaced word is found whole, in any letter case and in the plural", () => {
  assert.deepEqual(replacedWords("Each Criterion, and an actor."), ["criterion", "actor"]);
  assert.deepEqual(replacedWords("criteria VARIANTS"), ["criterion", "variant"]);
  assert.deepEqual(replacedWords("the plausible\nranges"), ["plausible range"]);
  assert.deepEqual(replacedWords("Factors, invariant, a plausible wide range"), []);
});
