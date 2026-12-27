import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { after, test } from "node:test";
import { entryFields, initialised, known, wrongNames } from "./names.ts";

// What exists is asked once, because it takes the most time. So its folders
// outlive each test.
const cleanUp: (() => void)[] = [];
after(() => {
  for (const clean of cleanUp) clean();
});
const outside = { after: (clean: () => void) => cleanUp.push(clean) };
const folder = initialised(outside);
const names = known(outside, folder);

const code = (text: string) => `Write \`${text}\` here.\n`;

const block = (language: string, text: string) => `\n\`\`\`${language}\n${text}\n\`\`\`\n`;

/** Beside each name that exists, ones like it that don't, or not there. */
const NAMES: [kind: string, exists: string[], wrong: string[]][] = [
  ["the program", ["sonometer", "node_modules/.bin/sonometer"], ["npx sonometer", "sonometre"]],
  [
    "a command",
    ["sonometer check", "node_modules/.bin/sonometer plan"],
    ["sonometer run", "sonometer check now"],
  ],
  [
    "an option",
    ["sonometer plan --width 25", "sonometer check --json", "--trials"],
    ["sonometer check --width 25", "sonometer init --json", "sonometer plan --wide 25", "--wide"],
  ],
  ["a table", ["[[eval]]", "[eval.judge]"], ["[[evals]]", "[eval]", "[[eval.judge]]"]],
  [
    "a table with a name of one's own",
    ["[eval.assertions.my-own]", "[eval.roles.judge]"],
    ["[eval.assertion.my-own]", "[eval.roles.actor]"],
  ],
  ["a list in another file", ["[[price]]", "[[requirement]]"], ["[[prices]]", "[price]"]],
  ["a field", ["trials_per_case", "validation_set"], ["trials", "validation-set"]],
  [
    "a field of another file",
    ["source", "read_on", "approved_by", "format"],
    ["sources", "approver"],
  ],
  ["a field of a validation set", ["shown", "verdict"], ["showed", "verdikt"]],
  ["a check", ["happens_anyway", "scorer_tested"], ["happens-anyway", "scorer_test"]],
  ["a state", ["not known", "problem", "careful", "fine"], ["unknown", "bad"]],
  ["a building block", ["not_contains", "until_reached", "any_of"], ["lacks", "until_done"]],
  [
    "a field and its value",
    [
      'metric = "pass_rate"',
      'kind = "named"',
      'use = "own"',
      "trials_per_case = 4",
      'approved_by = "Ada"',
      'validation_set = "evals/a.json"',
      'validation_set = "private:spring"',
      'source = "https://example.com/prices"',
    ],
    [
      'metric = "fixed"',
      'metrics = "pass_rate"',
      'scorer = "own"',
      'stopping_rule = "pass_rate"',
      'planted_text = "case:colour"',
      'planted_text = "private:planted"',
      'approver = "Ada"',
      "metric = pass_rate",
    ],
  ],
  ["an input", ["case:planted", "{planted}"], ["case:colour", "file:planted", "{colour}"]],
  [
    "a path",
    ["evals/cases.json", ".sonometer/projects/", ".sonometer/exceptions.toml", "AGENTS.md"],
    ["evals/case.json", ".sonometer/skills/plan/SKILL.md", "fields.md", "/etc/hosts.toml"],
  ],
];

test("a name that exists is accepted, and one that doesn't is caught", () => {
  for (const [kind, exists, wrong] of NAMES) {
    assert.deepEqual(wrongNames(exists.map(code).join("\n"), names), [], kind);
    assert.deepEqual(wrongNames(wrong.map(code).join("\n"), names), wrong, kind);
  }
});

test("the names in a block are held to the table they are in", () => {
  const caught = (language: string, text: string) => wrongNames(block(language, text), names);
  assert.deepEqual(caught("sh", "sonometer plan --width 25\nsonometer check"), []);
  assert.deepEqual(caught("sh", "sonometer check\nsonometer run"), ["sonometer run"]);
  const inside = "1. Do it.\n\n   ```sh\n   sonometer run\n   ```\n";
  assert.deepEqual(wrongNames(inside, names), ["sonometer run"]);
  const judge = '[eval.roles.judge]\nmodel = "a"\n\n[[eval.control]]\nkind = "argued"';
  assert.deepEqual(caught("toml", judge), []);
  assert.deepEqual(caught("toml", judge.replace("model", "kind")), ['kind = "a"']);
  assert.deepEqual(caught("toml", judge.replace("argued", "fixed")), ['kind = "fixed"']);
  assert.deepEqual(caught("toml", judge.replace("control", "controls")), [
    "[[eval.controls]]",
    'kind = "argued"',
  ]);
  assert.deepEqual(caught("toml", '[[requirement]]\nid = "R1"\nname = "a"'), ['name = "a"']);
  assert.deepEqual(caught("toml", 'format = 1\nmodel = "a"'), ['model = "a"']);
  assert.deepEqual(caught("toml", "a = "), ["a block that is not TOML"]);
  assert.deepEqual(caught("json", "[]"), []);
  assert.deepEqual(caught("", "sonometer check"), ["a block of no language"]);
});

test("a field of a validation set is known by what is said when it is left out", () => {
  const fields = ["id", "shown", "verdict", "assertion"];
  assert.deepEqual(entryFields(outside, [...fields, "colour"]), fields);
});

test("the page of fields names only what exists", () => {
  const page = readFileSync(join(folder, ".sonometer/skills/write-an-eval/fields.md"));
  const wrong = wrongNames(page.toString(), names);
  assert.deepEqual(wrong, []);
});
