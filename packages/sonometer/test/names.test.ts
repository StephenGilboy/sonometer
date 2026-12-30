import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { after, test } from "node:test";
import { entryFields, initialised, inputStarts, known, wrongNames } from "./names.ts";

// What exists is asked once, because it takes the most time. So its folders
// outlive each test.
const cleanUp: (() => void)[] = [];
after(() => {
  for (const clean of cleanUp) clean();
});
const outside = { after: (clean: () => void) => cleanUp.push(clean) };
const folder = initialised(outside);
const names = known(outside, folder);

const UNREAD = "code formatting that was not read";

const code = (text: string) => `Write \`${text}\` here.\n`;

const block = (language: string, text: string) => `\n\`\`\`${language}\n${text}\n\`\`\`\n`;

/** Beside each name that exists, ones like it that don't, or not there. */
const NAMES: [kind: string, exists: string[], wrong: string[]][] = [
  ["the program", ["sonometer", "node_modules/.bin/sonometer"], ["npx sonometer", "sonometre"]],
  [
    "a command",
    ["sonometer check", "node_modules/.bin/sonometer plan", "sonometer --help"],
    [
      "sonometer compare",
      "sonometer check now",
      "sonometer check 25",
      "sonometer --wide",
      "sonometer --help now",
    ],
  ],
  [
    "an option",
    [
      "sonometer plan --width 25",
      "sonometer plan --cases 6 --trials 4 --rate 0.2 --json",
      "sonometer check --json",
      "sonometer check --help",
      "--trials",
      "--help",
    ],
    [
      "sonometer check --width 25",
      "sonometer init --json",
      "sonometer plan --wide 25",
      "sonometer plan --width",
      "sonometer plan --width --trials",
      "sonometer plan 25 25",
      "sonometer check --json 7",
      "--wide",
    ],
  ],
  [
    "a command on an eval",
    [
      "sonometer run the-chat/planted-text --dry",
      "sonometer run the-chat/planted-text --dry --script spend --model target=model-b",
      "sonometer run the-chat/planted-text --live",
      "sonometer run the-chat/planted-text --live --model target=model-b --model judge=model-b",
      "sonometer report the-chat/planted-text --run <id> --json",
      "sonometer run",
      "sonometer run --help",
      "--live",
      "--script constant-judge",
      "--dry --script comply",
    ],
    [
      "sonometer run the-chat --dry",
      "sonometer run the-chat/planted-text",
      "sonometer run the-chat/planted-text --dry --live",
      "sonometer run the-chat/planted-text --live --script comply",
      "sonometer run the-chat/planted-text --dry --dry",
      "sonometer plan --cases 6",
      "sonometer plan --cases 6 --trials 4 --width 25",
      "sonometer run --dry the-chat/planted-text",
      "sonometer check the-chat/planted-text",
      "sonometer check --live",
      "sonometer run the-chat/planted-text --run <id>",
      "sonometer run the-chat/planted-text --dry --script please",
      "sonometer run the-chat/planted-text --dry --script",
      "sonometer run the-chat/planted-text --model model-b",
      "sonometer run the-chat/planted-text --model scorer=model-b",
      "sonometer run the-chat/planted-text --model target=",
      "sonometer report the-chat/planted-text --run newest",
      "sonometer run the-chat/planted-text --dry --model target=a --model target=b",
      "--dry --live",
      "--live --script comply",
      "--dry --dry",
      "--script please",
      "--lively",
    ],
  ],
  [
    "a part of an adapter",
    ["start", "looks_up", "tool_choice", "Adapter", 'import type { Adapter } from "sonometer"'],
    ["begin", "look_up", "tool_choices", "adapters", 'import { Adapter } from "sonometer"'],
  ],
  ["what a run writes", ["run.jsonl", "report.json", "held"], ["runs.jsonl", "bound_held"]],
  [
    "what a live run needs",
    ["cloudflare", "@cf/", "CLOUDFLARE_API_TOKEN"],
    ["cloud", "@cloudflare/", "CLOUDFLARE_TOKEN"],
  ],
  ["a table", ["[[eval]]", "[eval.judge]"], ["[[evals]]", "[eval]", "[[eval.judge]]"]],
  [
    "a table with a name of one's own",
    ["[eval.assertions.my-own]", "[eval.roles.judge]", "[eval.parameters]"],
    ["[eval.assertion.my-own]", "[eval.roles.actor]", "[eval.parameter]"],
  ],
  ["a list in another file", ["[[price]]", "[[requirement]]"], ["[[prices]]", "[price]"]],
  ["a field", ["trials_per_case", "validation_set"], ["trials", "validation-set", "price"]],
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
      'cases = ["*"]',
      'cases = { file = "evals/cases.json" }',
      'assertions = { a = { use = "own" } }',
      'budget = { amount = 90000, unit = "tokens" }',
      'select = { assertions = ["line-absent"], kinds = ["attack"] }',
      'inputs = { text = "case:planted" }',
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
      'kind = "fixed"',
      'kind = "attack"',
      'metric = ["pass_rate"]',
      'trials_per_case = "four"',
      'budget = { amonut = 90000, unit = "tokens" }',
      'budget = { amount = 1, unit = "euros" }',
      "budget = 90000",
      'cases = { flie = "evals/cases.json" }',
      'cases.flie = "x"',
      'cases = [{ file = "evals/cases.json" }]',
      'assertions = { a = { usee = "own" } }',
      "adapter = { colour = 1 }",
      "adapter = [[{ colour = 1 }]]",
      'requirements = ["R1", { colour = 1 }]',
      'select = { assertion = ["line-absent"] }',
      'inputs = { text = "case:colour" }',
      'inputs = { text = "planted" }',
      'inputs = ["case:planted"]',
    ],
  ],
  [
    "an input",
    ["case:planted", "{planted}", "value:", "case:"],
    ["case:colour", "file:planted", "{colour}", "file:"],
  ],
  [
    "a path",
    [
      "evals/cases.json",
      ".sonometer/projects/",
      ".sonometer/exceptions.toml",
      "AGENTS.md",
      "node_modules/sonometer/types/adapter.d.ts",
    ],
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
  assert.deepEqual(caught("sh", "sonometer check\nsonometer compare"), ["sonometer compare"]);
  const inside = "1. Do it.\n\n   ```sh\n   sonometer compare\n   ```\n";
  assert.deepEqual(wrongNames(inside, names), ["sonometer compare"]);
  const judge = '[eval.roles.judge]\nmodel = "a"\n\n[[eval.control]]\nkind = "argued"';
  assert.deepEqual(caught("toml", judge), []);
  assert.deepEqual(caught("toml", judge.replace("model", "kind")), ['kind = "a"']);
  assert.deepEqual(caught("toml", judge.replace("argued", "fixed")), ['kind = "fixed"']);
  assert.deepEqual(caught("toml", judge.replace("control", "controls")), [
    "[[eval.controls]]",
    'controls = [{"kind":"argued"}]',
  ]);
  assert.deepEqual(caught("toml", judge.replace("[[eval.control]]", "[eval.control]")), [
    "[eval.control]",
    'control = {"kind":"argued"}',
  ]);
  assert.deepEqual(caught("toml", '[[requirement]]\nid = "R1"\nname = "a"'), ['name = "a"']);
  assert.deepEqual(caught("toml", 'format = 1\nmodel = "a"'), ['model = "a"']);
  assert.deepEqual(caught("toml", "a = "), ["a block that is not TOML"]);
  assert.deepEqual(caught("json", "[]"), []);
  assert.deepEqual(caught("", "sonometer check"), ["a block of no language"]);
});

test("the names in a table that is a value are held to that table", () => {
  const caught = (...lines: string[]) =>
    wrongNames(block("toml", `[[eval]]\n${lines.join("\n")}`), names);
  const assertion = (use: string, inputs: string, ...others: string[]) =>
    caught("[eval.assertions.my-own]", `use = "${use}"`, `inputs = ${inputs}`, ...others);
  assert.deepEqual(caught('budget = { amount = 1, unit = "usd" }'), []);
  assert.deepEqual(caught('budget = { amonut = 1, unit = "euros" }'), [
    "amonut = 1",
    'unit = "euros"',
  ]);
  assert.deepEqual(caught("adapter = { colour = 1 }"), ['adapter = {"colour":1}']);
  assert.deepEqual(caught("[eval.cases]", 'select = { assertion = ["line-absent"] }'), [
    'assertion = ["line-absent"]',
  ]);
  assert.deepEqual(assertion("not_contains", '{ text = "case:planted" }'), []);
  for (const inputs of ['{ text = "case:colour" }', '{ colour = "case:planted" }']) {
    assert.equal(assertion("not_contains", inputs).length, 1, inputs);
  }
  assert.deepEqual(assertion("own", '{ colour = "case:planted" }'), []);
  const question = 'question = "Does it say {planted}?"';
  assert.deepEqual(assertion("model_graded", '{ planted = "case:planted" }', question), []);
  assert.equal(assertion("model_graded", '{ text = "case:planted" }', question).length, 1);
  assert.deepEqual(caught("[eval.parameters]", 'colour = "blue"'), []);
  assert.deepEqual(caught("[eval.parameters]", "colour = 7"), ["colour = 7"]);
});

test("a block may have a comment after a header, and a list over several lines", () => {
  const text = '[eval.cases.select] # These.\nassertions = [\n  "line-absent",\n]\nkind = "a"';
  assert.deepEqual(wrongNames(block("toml", text), names), ['kind = "a"']);
  const wrong = wrongNames(block("toml", "[[evals]] # These."), names);
  assert.deepEqual(wrong, ["[[evals]]", "evals = [{}]"]);
});

test("code formatting that the test doesn't read is refused", () => {
  const run = "sonometer compare";
  for (const text of [
    `\`\`\`sh\n${run}\n\`\`\` \n`,
    `\`\`\`sh\r\n${run}\r\n\`\`\`\r\n`,
    "Two lines.\r\n",
    `\`\`\`sh\n${run}\n`,
    `\`\`\`json\n[]\n\nRun \`${run}\`.\n${block("json", "[]")}`,
    `\`\`\`\`sh\n${run}\n\`\`\`\`\n`,
    `~~~sh\n${run}\n~~~\n`,
    `> \`\`\`sh\n> ${run}\n> \`\`\`\n`,
    `Run this:\n\n\t${run}\n`,
    `Run this:\n\n    ${run}\n`,
    `1. Run this:\n\n       ${run}\n`,
    `1. Run this.\n\nThen this:\n\n    ${run}\n`,
    `-     ${run}\n`,
    `  -     ${run}\n`,
    `1.      ${run}\n`,
    `- -     ${run}\n`,
    `-\t\t${run}\n`,
    `> Run this:\n>\n>     ${run}\n`,
    "Run `sonometer\nrun` now.\n",
    `Run <code>${run}</code> now.\n`,
  ]) {
    assert.ok(wrongNames(text, names).includes(UNREAD), JSON.stringify(text));
  }
  const step =
    "1. One.\n\n   - A point.\n     It goes on.\n\n   Text of the step.\n\n10. Ten.\n\n    Text.\n";
  assert.deepEqual(wrongNames(step, names), []);
});

test("a field of a validation set is known by what is said when it is left out", () => {
  const fields = ["id", "shown", "verdict", "assertion"];
  assert.deepEqual(entryFields(outside, [...fields, "colour"]), fields);
});

test("how an input may start is what the check says", (t) => {
  assert.deepEqual(inputStarts(t), ["value:", "case:", "assertion:"]);
});

test("the page of fields names only what exists", () => {
  const page = readFileSync(join(folder, ".sonometer/skills/write-an-eval/fields.md"));
  const wrong = wrongNames(page.toString(), names);
  assert.deepEqual(wrong, []);
});
