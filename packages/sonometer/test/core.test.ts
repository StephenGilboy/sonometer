import assert from "node:assert/strict";
import { test } from "node:test";
import { casesNeeded, list, namedFiles, plannedIntervals } from "../src/core.ts";
import type { Reply, SourceFile } from "../types/answers.d.ts";
import { readSchema, type Schema } from "./schema.ts";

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

/** A project file with an eval that names three files, and an own assertion. */
const PROJECT: SourceFile = {
  json: JSON.stringify({
    eval: [
      {
        adapter: "a.ts",
        cases: { file: "cases.json" },
        judge: { validation_set: "set.json" },
        assertions: { marker: { use: "own", scorer: "person" } },
      },
    ],
  }),
};

test("the list reaches TypeScript under the names the Rust types give them", () => {
  const { list: listed, unread } = list({
    open: { open: { "a.toml": PROJECT, "b.toml": { not_toml: { line: 7 } } } },
  });
  assert.deepEqual(numbers(listed.format, listed.entries.length), [1, 23]);
  const first = listed.entries[0];
  assert.deepEqual(
    [first?.kind, first?.name, first?.scorer, first?.inputs, first?.fields, first?.own],
    ["assertion", "not_contains", "code", ["text"], [], false],
  );
  assert.equal(first?.passes_when, "The text does not appear in what the target showed.");
  const last = listed.entries.at(-1);
  assert.deepEqual([last?.name, last?.scorer, last?.own], ["marker", "person", true]);
  assert.equal(unread.length, 1);
  assert.match(unread[0] ?? "", /b\.toml.* on line 7/);
});

test("the list tells what was found of each folder", () => {
  const rows: [Parameters<typeof list>[0], RegExp | undefined][] = [
    ["missing", undefined],
    [{ open: "missing" }, undefined],
    [{ blocked: "cannot_open" }, /^`\.sonometer` cannot be opened/],
    [{ open: { blocked: "leads_outside" } }, /^`\.sonometer\/projects` is a link/],
  ];
  for (const [root, says] of rows) {
    const { list: listed, unread } = list(root);
    assert.equal(listed.entries.length, 22);
    if (says === undefined) assert.deepEqual(unread, []);
    else assert.match(unread.join("\n"), says);
  }
});

test("the files that the definitions name reach TypeScript with their kinds", () => {
  const root = {
    sonometer: "missing",
    requirements: "missing",
    projects: { open: { "a.toml": PROJECT } },
    exceptions: "missing",
  } as const;
  assert.deepEqual(namedFiles({ open: root }), [
    { path: "a.ts", kind: "adapter" },
    { path: "cases.json", kind: "cases" },
    { path: "set.json", kind: "validation_set" },
  ]);
  assert.deepEqual(namedFiles("missing"), []);
});

test("a question that the core cannot read is an error and not an answer", () => {
  assert.throws(() => list(JSON.parse('{ "open": 3 }')), /^Error: Sonometer misread its own/);
  assert.throws(() => namedFiles(JSON.parse('"nowhere"')), /^Error: Sonometer misread its own/);
});

/**
 * The type of each field in a schema, and in the objects inside it, in order.
 * One that may be left out has a question mark, and comes after the others.
 */
function fieldTypes(schema: Schema, all = schema.$defs ?? {}): unknown {
  if (schema.$ref !== undefined)
    return fieldTypes(all[schema.$ref.replace("#/$defs/", "")] ?? {}, all);
  if (schema.anyOf !== undefined) return schema.anyOf.map((one) => fieldTypes(one, all));
  if (schema.enum !== undefined) return schema.enum;
  if (schema.const !== undefined) return [schema.const];
  if (schema.items !== undefined) return [schema.type, fieldTypes(schema.items, all)];
  const either = (schema.oneOf ?? []).map((one) => fieldTypes(one, all));
  if (schema.type !== "object") return schema.type ?? either;
  const { properties = {}, required = [] } = schema;
  const others = Object.keys(properties).filter((name) => !required.includes(name));
  const typed = (name: string) => fieldTypes(properties[name] ?? {}, all);
  return [
    ...required.map((name) => [name, typed(name)]),
    ...others.map((name) => [`${name}?`, typed(name)]),
    ...either,
  ];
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

test("the schema of the check has the fields of the answer, and only four may be left out", () => {
  const finding = [
    [
      "check",
      [
        "definition",
        "saw_it",
        "happens_anyway",
        "scorer_known",
        "scorer_tested",
        "picked_fairly",
        "independent",
        "finished",
        "enough",
      ],
    ],
    ["state", ["fine", "careful", "problem", "not known"]],
    ["file", "string"],
    ["sentence", "string"],
    // Texts, so none of them is ever null.
    ["case?", "string"],
    ["eval?", "string"],
    ["field?", "string"],
    ["needs?", "string"],
  ];
  const status = [["Not run yet"], ["Can't conclude"], ["Read with care"], ["Lean on it"]];
  const sentences = ["array", "string"];
  const role = [
    ["provider", "string"],
    ["model", "string"],
  ];
  const run = [
    ["run", "string"],
    ["started", "string"],
    [
      "roles",
      [
        ["attacker?", role],
        ["judge?", role],
        ["target?", role],
      ],
    ],
    ["parameters_that_differ", [["array", "null"], "string"]],
    ["status", status],
    ["remarks", sentences],
  ];
  const unreadable = [
    ["folder", "string"],
    ["run", ["string", "null"]],
    ["sentence", "string"],
    ["may_be_live", "boolean"],
  ];
  const evals = [
    ["id", "string"],
    ["cases", ["string", "null"]],
    ["status", status],
    ["run", [run, "null"]],
    ["others", ["array", run]],
    ["unreadable", ["array", unreadable]],
    ["remarks", sentences],
    ["estimated_cost", ["number", ["not recorded"]]],
  ];
  const exception = [
    ["eval", "string"],
    ["check", finding[0]?.[1]],
    ["reason", "string"],
    ["approved_by", "string"],
    [["change", ["does_not_apply"]]],
    [
      ["change", ["threshold"]],
      ["threshold", [["fine_width"]]],
      ["value", "number"],
    ],
  ];
  assert.deepEqual(fieldTypes(readSchema("check")), [
    ["format", "integer"],
    ["exit_code", "integer"],
    ["findings", ["array", finding]],
    ["evals", ["array", evals]],
    ["runs_not_looked_at", ["string", "null"]],
    ["files_hiding_evals", ["array", "string"]],
    ["requirements_not_tested", [["array", "null"], "string"]],
    ["files_hiding_requirements", ["array", "string"]],
    ["exceptions", ["array", exception]],
  ]);
});
