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

type Schema = {
  type?: string | string[];
  anyOf?: Schema[];
  items?: Schema;
  enum?: string[];
  $ref?: string;
  properties?: Record<string, Schema>;
  required?: string[];
  $defs?: Record<string, Schema>;
};

/** The type of each field in a schema, and in the objects inside it, in order. */
function fieldTypes(schema: Schema, all = schema.$defs ?? {}): unknown {
  if (schema.$ref !== undefined)
    return fieldTypes(all[schema.$ref.replace("#/$defs/", "")] ?? {}, all);
  if (schema.anyOf !== undefined) return schema.anyOf.map((one) => fieldTypes(one, all));
  if (schema.enum !== undefined) return schema.enum;
  if (schema.items !== undefined) return [schema.type, fieldTypes(schema.items, all)];
  if (schema.type !== "object") return schema.type;
  const { properties = {}, required = [] } = schema;
  assert.deepEqual(Object.keys(properties).sort(), [...required].sort(), "a field is optional");
  return required.map((name) => [name, fieldTypes(properties[name] ?? {}, all)]);
}

const bounds = [
  ["lower", "number"],
  ["upper", "number"],
];

test("the schema of the intervals has the fields of the answer, with their types", () => {
  const types: [string, unknown][] = [
    ["format", "integer"],
    ["cases", "integer"],
    ["trials", "integer"],
    ["rate", "number"],
    ["trials_interval", bounds],
    ["cases_interval", bounds],
  ];
  const answer = answered(plannedIntervals(5, 4, 0.2));
  assert.deepEqual(fieldTypes(readSchema("plan-intervals")), types);
  assert.deepEqual(
    types.map(([name]) => name),
    Object.keys(answer),
  );
  assert.deepEqual(
    bounds.map(([name]) => name),
    Object.keys(answer.cases_interval),
  );
});

test("the schema of the cases needed has the fields of the answer, with their types", () => {
  const types: [string, unknown][] = [
    ["format", "integer"],
    ["width", "number"],
    ["cases_needed", "integer"],
  ];
  assert.deepEqual(fieldTypes(readSchema("plan-cases-needed")), types);
  assert.deepEqual(
    types.map(([name]) => name),
    Object.keys(answered(casesNeeded(25))),
  );
});

test("the schema of the list has the fields of an entry, all of them required, with their types", () => {
  const entry = [
    ["kind", ["assertion", "scorer", "role", "metric", "stopping_rule", "control", "score"]],
    ["name", "string"],
    ["scorer", [["code", "judge", "person"], "null"]],
    [
      "inputs",
      [
        ["array", "null"],
        ["text", "any_of", "multiple", "calls", "reference"],
      ],
    ],
    ["fields", [["array", "null"], "string"]],
    ["passes_when", ["string", "null"]],
    ["own", "boolean"],
  ];
  assert.deepEqual(fieldTypes(readSchema("list")), [
    ["format", "integer"],
    ["entries", ["array", entry]],
  ]);
});

function readSchema(name: string): Schema {
  const file = join(import.meta.dirname, "../types", `${name}.schema.json`);
  return JSON.parse(readFileSync(file, "utf8"));
}
