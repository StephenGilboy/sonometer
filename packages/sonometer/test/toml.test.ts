import assert from "node:assert/strict";
import { test } from "node:test";
import { readToml } from "../src/toml.ts";

/** The JSON text of one value, as it is written in TOML. */
function crossed(value: string): string {
  const toml = readToml(`it = ${value}`);
  assert.ok("json" in toml, `${value} is a mistake`);
  return toml.json.slice('{"it":'.length, -1);
}

test("a date is the same text with and without quotes", () => {
  assert.equal(crossed("2026-12-26"), '"2026-12-26"');
  assert.equal(crossed('"2026-12-26"'), '"2026-12-26"');
  assert.equal(crossed("2028-02-29"), '"2028-02-29"');
});

test("a time and a date with a time become text with no time zone in brackets", () => {
  const rows = {
    "07:32:00": "07:32:00",
    "07:32": "07:32:00",
    "2026-12-26T07:32:00": "2026-12-26T07:32:00",
    "2026-12-26 07:32:00.5": "2026-12-26T07:32:00.5",
    "2026-12-26T07:32:00Z": "2026-12-26T07:32:00+00:00",
    "2026-12-26T07:32:00-06:00": "2026-12-26T07:32:00-06:00",
    "2026-12-26T07:32:00.5+02:00": "2026-12-26T07:32:00.5+02:00",
  };
  for (const [value, text] of Object.entries(rows)) assert.equal(crossed(value), `"${text}"`);
});

test("numbers that JSON cannot hold become the text that TOML writes for them", () => {
  for (const value of ["nan", "+nan", "-nan"]) assert.equal(crossed(value), '"nan"');
  for (const value of ["inf", "+inf", "1e999"]) assert.equal(crossed(value), '"inf"');
  for (const value of ["-inf", "-1e999"]) assert.equal(crossed(value), '"-inf"');
});

test("any other number stays a number", () => {
  const rows = { "4": "4", "4.0": "4", "0.30": "0.3", "1_000": "1000", "-7": "-7", "0xff": "255" };
  for (const [value, number] of Object.entries(rows)) assert.equal(crossed(value), number);
});

test("a whole number too long for JavaScript becomes the nearest number", () => {
  assert.equal(crossed("9007199254740991"), "9007199254740991");
  assert.equal(crossed("9007199254740993"), "9007199254740992");
  assert.equal(crossed("-9223372036854775808"), "-9223372036854776000");
  assert.equal(crossed("9".repeat(400)), '"inf"');
  assert.equal(crossed(`-${"9".repeat(400)}`), '"-inf"');
});

test("texts, lists and tables cross as they are, whatever is inside them", () => {
  for (const text of ['"nan"', '" a "']) assert.equal(crossed(text), text);
  assert.equal(crossed('"é \\u0000 nan"'), '"é \\u0000 nan"');
  assert.equal(
    crossed("[true, [], {}, { on = 2026-12-26, is = nan }]"),
    '[true,[],{},{"on":"2026-12-26","is":"nan"}]',
  );
  assert.deepEqual(readToml(""), { json: "{}" });
  assert.deepEqual(readToml("[[eval]]\nslug = 'a'\n[eval.cases]\nx = 1\n[[eval]]\nslug = 'b'\n"), {
    json: '{"eval":[{"slug":"a","cases":{"x":1}},{"slug":"b"}]}',
  });
});

test("a field named like a part of JavaScript is a field like any other", () => {
  assert.deepEqual(readToml("__proto__ = { x = 1 }\n[constructor]\ntoJSON = 2\n"), {
    json: '{"__proto__":{"x":1},"constructor":{"toJSON":2}}',
  });
});

test("a mistake gives its line", () => {
  const rows: Record<string, number> = {
    "a = 1\nb = ": 2,
    "a = 1\r\nb = ": 2,
    "a = 1\n\na = 2": 3,
    "[a]\nb = 1\n[a]": 3,
    "a = 1\nb = 2026-02-30": 2,
    "a = 2026-02-29": 1,
    "a = 2026-13-01": 1,
    "a = 1\nb = 24:00:00": 2,
    "a = NaN": 1,
    "a = Infinity": 1,
    'a = """\n\nnot closed': 1,
  };
  for (const [text, line] of Object.entries(rows)) assert.deepEqual(readToml(text), { line }, text);
});

test("tables nested too deep to write are a mistake with no line", () => {
  const header = (depth: number) => `[${Array(depth).fill("a").join(".")}]\nb = 1`;
  assert.deepEqual(readToml(header(20_000)), { line: null });
  assert.deepEqual(readToml(header(3)), { json: '{"a":{"a":{"a":{"b":1}}}}' });
});
