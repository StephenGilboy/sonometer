import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { casesNeeded, plannedIntervals } from "../src/core.ts";
import type { Reply } from "../types/answers.d.ts";

function answered<T>(reply: Reply<T>): T {
  if ("refused" in reply) throw new Error(reply.refused);
  return reply.answer;
}

/** Takes only numbers, so a type that isn't `number` stops `tsc`. */
const numbers = (...values: number[]) => values;

/** A bound as it was published: in points, to one decimal place. */
const points = (bound: number) => Number((bound * 100).toFixed(1));

test("the intervals reach TypeScript under the names the Rust types give them", () => {
  const answer = answered(plannedIntervals(5, 4, 0.2));
  assert.deepEqual(
    numbers(answer.format, answer.cases, answer.trials, answer.rate),
    [1, 5, 4, 0.2],
  );
  assert.deepEqual(
    numbers(answer.trials_interval.lower, answer.trials_interval.upper).map(points),
    [5.7, 43.7],
  );
  assert.deepEqual(
    numbers(answer.cases_interval.lower, answer.cases_interval.upper).map(points),
    [0.5, 71.6],
  );
});

test("a rate that is left out is 0", () => {
  assert.deepEqual(plannedIntervals(6, 4), plannedIntervals(6, 4, 0));
  assert.equal(answered(plannedIntervals(6, 4)).rate, 0);
});

test("the cases needed reach TypeScript under the names the Rust types give them", () => {
  const { format, width, cases_needed } = answered(casesNeeded(25));
  assert.deepEqual(numbers(format, width, cases_needed), [1, 25, 13]);
});

test("a refusal is a sentence and not an exception", () => {
  assert.deepEqual(plannedIntervals(1.5, 4), {
    refused: "The number of cases must be a whole number.",
  });
  assert.deepEqual(casesNeeded(0), {
    refused: "The width must be more than 0 points and at most 100.",
  });
});

const schemas: [string, object][] = [
  ["plan-intervals", answered(plannedIntervals(5, 4, 0.2))],
  ["plan-cases-needed", answered(casesNeeded(25))],
];
for (const [name, answer] of schemas) {
  test(`the schema ${name} asks for exactly the fields of the answer`, () => {
    const file = join(import.meta.dirname, "../types", `${name}.schema.json`);
    const schema = JSON.parse(readFileSync(file, "utf8"));
    assert.deepEqual(Object.keys(schema.properties).sort(), Object.keys(answer).sort());
    assert.deepEqual(schema.required, Object.keys(answer));
  });
}
