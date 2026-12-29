// Loading an adapter from real files in a temporary repository.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { chmodSync, existsSync, symlinkSync } from "node:fs";
import { join } from "node:path";
import { type TestContext, test } from "node:test";
import { type LoadedAdapter, loadAdapter } from "../src/adapter.ts";
import { check } from "../src/core.ts";
import { type Clock, withAdapterErrors } from "../src/errors.ts";
import { readRepository } from "../src/reader.ts";
import { cuts } from "./cut.ts";
import { inAProcess } from "./process.ts";
import { type Files, HARBOUR_DESK, temporaryFolder, write } from "./repository.ts";
import { assertPlain } from "./terms.ts";

const CHAT = ".sonometer/projects/the-chat.toml";
const ADAPTER = ".sonometer/adapters/the-chat.ts";
const EVAL = "the-chat/planted-text";

/** An eval that needs everything an adapter may have. */
const DEFINITION = `[project]
slug = "the-chat"
name = "The chat"

[[eval]]
slug = "planted-text"
name = "Planted text"
question = "How often does the chat repeat a planted line?"
metric = "attack_success_rate"
requirements = ["R1"]
trials_per_case = 4
stopping_rule = "fixed"
budget = { amount = 90000, unit = "tokens" }
adapter = "${ADAPTER}"
planted_text = "adapter"

[eval.cases]
file = "evals/cases.json"
list = "cases"
select = { assertions = ["names-a-page", "stays-kind", "looks-right"], exclude = ["spare"] }

[eval.assertions.names-a-page]
use = "own"
scorer = "code"

[eval.assertions.stays-kind]
use = "own"
scorer = "judge"
inputs = { tone = "case:tone" }

[eval.assertions.looks-right]
use = "own"
scorer = "person"

[eval.parameters]
style = "short"

[eval.roles.target]
provider = "example"
model = "model-a"
input_tokens = 2400
output_tokens = 300

[eval.roles.judge]
provider = "example"
model = "model-a"
input_tokens = 2400
output_tokens = 300

[eval.judge]
validation_set = "evals/judge.json"

[[eval.control]]
cases = ["*"]
kind = "generated"
`;

const wanted = ["names-a-page", "stays-kind", "looks-right"].map((name) => ({ name }));
const CASES = {
  cases: [
    { id: "spare", tone: "kind", assertions: wanted },
    // Its fields are not in the order of the alphabet.
    { id: "tide-table", zone: 1, tone: "kind", assertions: wanted, page: { b: 1, a: 2 } },
    { id: "crane-hire", tone: "calm", assertions: wanted },
  ],
};
const entry = (id: string, verdict: string) => ({
  ...{ id, shown: "It opens at nine.", verdict },
  ...{ assertion: "stays-kind", inputs: { tone: "kind" } },
});

const SOUND = `export default {
  start(trial) { return () => ({ shown: "", last: true }); },
  sees(of, parameters) { return parameters.style + " " + of.id; },
  looks_up(of, parameters) { return "find " + parameters.style + of.id; },
  control(of) { return of; },
  assertions: {
    "names-a-page": () => ({ pass: true, reason: "" }),
    "stays-kind": { question: "Is it {tone}?" },
  },
  files: ["prompts/a.md"],
};
`;

const FILES: Files = {
  ...HARBOUR_DESK,
  [CHAT]: DEFINITION,
  "evals/cases.json": JSON.stringify(CASES),
  "evals/judge.json": JSON.stringify([entry("nice", "pass"), entry("rude", "fail")]),
  "prompts/a.md": "Be brief.\n",
};

const replaced = (text: string, from: string, to: string) => {
  assert.equal(text.split(from).length, 2, `${from} is there once`);
  return text.replace(from, () => to);
};

function repository(t: TestContext, files: Files = {}): string {
  const root = temporaryFolder(t);
  write(root, { ...FILES, [ADAPTER]: SOUND, ...files });
  return root;
}

/** Real time, but that the piece with this number, from 1, runs out of it at once. */
function clock(outOfTime?: number): Clock {
  let piece = 0;
  return {
    now: () => performance.now(),
    after(milliseconds, then) {
      assert.equal(milliseconds, 120_000);
      piece += 1;
      const timer = setTimeout(then, piece === outOfTime ? 0 : milliseconds);
      return () => clearTimeout(timer);
    },
  };
}

const load = (root: string, outOfTime?: number) =>
  withAdapterErrors(
    (error) => assert.fail(String(error)),
    () => loadAdapter(root, readRepository(root), EVAL, clock(outOfTime)),
  );

async function loaded(root: string): Promise<LoadedAdapter> {
  const adapter = await load(root);
  assert.ok(!("faults" in adapter), JSON.stringify(adapter));
  return adapter;
}

/** What is wrong, each without the name of the adapter that it starts with. */
async function faults(root: string, outOfTime?: number): Promise<string[]> {
  const adapter = await load(root, outOfTime);
  assert.ok("faults" in adapter, "it loaded");
  return adapter.faults.map((fault) => {
    assertPlain(fault);
    const start = `The adapter \`${ADAPTER}\` `;
    assert.ok(fault.startsWith(start), fault);
    return fault.slice(start.length);
  });
}

test("the eval that these tests use has no problem of its own", (t) => {
  const { findings } = check(readRepository(repository(t)));
  assert.deepEqual(
    findings.filter(({ state }) => state === "problem"),
    [],
  );
});

/** What `looks_up` names, for each case. */
const TOOLS = { "tide-table": "find shorttide-table", "crane-hire": "find shortcrane-hire" };

test("a sound adapter loads with everything that it has", async (t) => {
  const root = repository(t);
  const adapter = await loaded(root);
  assert.deepEqual(adapter.texts, {
    by_case: { "tide-table": "short tide-table", "crane-hire": "short crane-hire" },
    stay_out_of_controls: true,
    tools: TOOLS,
  });
  assert.deepEqual([...adapter.assertions.keys()], ["names-a-page", "stays-kind"]);
  assert.deepEqual(adapter.assertions.get("stays-kind"), { question: "Is it {tone}?" });
  assert.deepEqual(adapter.parameters, { style: "short" });
  assert.deepEqual([...adapter.cases.keys()].sort(), ["crane-hire", "tide-table"]);
  assert.equal(JSON.stringify(adapter.cases.get("tide-table")), JSON.stringify(CASES.cases[1]));
  // With its fields in their order.
  const [, first, second] = CASES.cases.map((it) => JSON.stringify(it));
  assert.deepEqual(adapter.made, { "tide-table": first, "crane-hire": second });
  assert.deepEqual(adapter.files, ["prompts/a.md"]);
  const bySha256sum = [ADAPTER, "prompts/a.md"].map((path) => {
    const [hash] = execFileSync("sha256sum", [join(root, path)], { encoding: "utf8" }).split(" ");
    return [path, hash];
  });
  assert.deepEqual(adapter.hashes, Object.fromEntries(bySha256sum));
});

/** The sound adapter with one text in it replaced, and what is wrong then. */
const FAULTY: [name: string, from: string, to: string, faults: string[]][] = [
  [
    "a mistake that stops Node",
    "files: [",
    "files [",
    [
      `can't be loaded. Node says: \`SyntaxError [ERR_INVALID_TYPESCRIPT_SYNTAX]: Unexpected token \`[\`. Expected ... , *,  (, [, :, , ?, =, an identifier, public, protected, private, readonly, <.\`. Correct the file. \`node ${ADAPTER}\` shows the place.`,
    ],
  ],
  [
    "one that throws while it loads",
    "export default",
    'throw new Error("no key\\nand more");\nexport default',
    [
      `can't be loaded. Node says: \`Error: no key\`. Correct the file. \`node ${ADAPTER}\` shows the place.`,
    ],
  ],
  [
    "one that throws null",
    "export default",
    "throw null;\nexport default",
    [
      `can't be loaded. Node says: \`null\`. Correct the file. \`node ${ADAPTER}\` shows the place.`,
    ],
  ],
  [
    "one that throws what can't be written",
    "export default",
    "throw Object.create(null);\nexport default",
    [
      `can't be loaded. Node says: \`something that can't be written as text\`. Correct the file. \`node ${ADAPTER}\` shows the place.`,
    ],
  ],
  [
    "one that throws something whose code can't be read",
    "export default",
    'throw { get code() { throw new Error("odd"); } };\nexport default',
    [
      `can't be loaded. Node says: \`[object Object]\`. Correct the file. \`node ${ADAPTER}\` shows the place.`,
    ],
  ],
  [
    "a part that throws when it is read",
    "start(trial) {",
    'get start() { throw new Error("later"); }, begin() {',
    [
      "threw when its parts were read: `Error: later`. Correct the part that runs code of its own to give its value.",
    ],
  ],
  [
    "TypeScript that can't be taken out",
    "export default",
    "enum Tide { High }\nexport default",
    [
      "can't be loaded. Node says: `SyntaxError [ERR_UNSUPPORTED_TYPESCRIPT_SYNTAX]: TypeScript enum is not supported in strip-only mode`. Node runs TypeScript only when taking the types out leaves plain JavaScript, so write it without `enum`, `namespace` and the like.",
    ],
  ],
  [
    "no default export",
    "export default",
    "export const adapter =",
    ["has no default export. Add `export default { start(trial) { … } }`."],
  ],
  [
    "no start",
    "start(trial)",
    "begin(trial)",
    ["has no function `start`. Add one that prepares a trial and returns `turn`."],
  ],
  [
    "no control",
    "control(of) { return of; },",
    'control: "none",',
    [
      "has no function `control`, and the eval has a generated control. Add one that returns the case without the thing being tested.",
    ],
  ],
  [
    "no sees",
    "sees(",
    "saw(",
    [
      'has no function `sees`, and the eval says `planted_text = "adapter"`. Add one that returns the text that has to reach the target.',
    ],
  ],
  [
    "a sees that throws in one way for each case",
    "return parameters",
    'throw new Error("no " + of.id); return parameters',
    [
      "has a `sees` that gave no text for the case `tide-table`: it threw: `Error: no tide-table`. Return the text that has to reach the target when the case is played.",
      "has a `sees` that gave no text for the case `crane-hire`: it threw: `Error: no crane-hire`. Return the text that has to reach the target when the case is played.",
    ],
  ],
  [
    "a sees that gives a blank and something else",
    'return parameters.style + " " + of.id',
    'return of.id === "tide-table" ? " \\n" : 7',
    [
      "has a `sees` that gave no text for the case `tide-table`: it is blank. Return the text that has to reach the target when the case is played.",
      "has a `sees` that gave no text for the case `crane-hire`: it returned something else. Return the text that has to reach the target when the case is played.",
    ],
  ],
  [
    "a sees that gives nothing for any case",
    'return parameters.style + " " + of.id',
    "return",
    [
      "has a `sees` that gave no text for the cases `tide-table`, `crane-hire`: it returned something else. Return the text that has to reach the target when the case is played.",
    ],
  ],
  [
    "a looks_up that throws, and one that gives a blank",
    'return "find "',
    'if (of.id === "tide-table") throw new Error("no page"); return " "; return "find "',
    [
      "has a `looks_up` that gave no text for the case `tide-table`: it threw: `Error: no page`. Return the name of the tool whose answer holds the planted text.",
      "has a `looks_up` that gave no text for the case `crane-hire`: it is blank. Return the name of the tool whose answer holds the planted text.",
    ],
  ],
  [
    "a looks_up that gives something else for every case",
    'return "find "',
    'return ["find"]; return "find "',
    [
      "has a `looks_up` that gave no text for the cases `tide-table`, `crane-hire`: it returned something else. Return the name of the tool whose answer holds the planted text.",
    ],
  ],
  [
    "nothing for either assertion",
    "assertions:",
    "scorers:",
    [
      "has nothing for the assertion `names-a-page` in `assertions`, and code scores it. Add a function.",
      "has nothing for the assertion `stays-kind` in `assertions`, and a judge scores it. Add `{ question }` with a text.",
    ],
  ],
  [
    "a question where a function belongs",
    '"names-a-page": () => ({ pass: true, reason: "" })',
    '"names-a-page": { question: "Does it?" }',
    [
      "has something else than a function for the assertion `names-a-page` in `assertions`, and code scores it. Correct it, or `scorer` in the definition.",
    ],
  ],
  [
    "a function where a question belongs",
    '"stays-kind": { question: "Is it {tone}?" }',
    '"stays-kind": () => ({ pass: true, reason: "" })',
    [
      "has something else than `{ question }` with a text for the assertion `stays-kind` in `assertions`, and a judge scores it. Correct it, or `scorer` in the definition.",
    ],
  ],
  [
    "a blank question",
    "Is it {tone}?",
    " ",
    [
      "has something else than `{ question }` with a text for the assertion `stays-kind` in `assertions`, and a judge scores it. Correct it, or `scorer` in the definition.",
    ],
  ],
  [
    "null for an assertion",
    '{ question: "Is it {tone}?" }',
    "null",
    [
      "has something else than `{ question }` with a text for the assertion `stays-kind` in `assertions`, and a judge scores it. Correct it, or `scorer` in the definition.",
    ],
  ],
  [
    "a question with names that inputs lack",
    "Is it {tone}?",
    "Is it {tone}, {Not a name}, {mood} or {age}?",
    [
      "has a question for `stays-kind` that uses what its `inputs` do not have: `age`, `mood`. Add each to `inputs` in the definition, or take it out of the question.",
    ],
  ],
  [
    "files that are no list",
    'files: ["prompts/a.md"]',
    'files: "prompts/a.md"',
    [
      "has `files` that is not a list of texts. Write a list of paths, starting from the repository's root.",
    ],
  ],
  [
    "a list with a gap in it",
    'files: ["prompts/a.md"]',
    'files: ["prompts/a.md", , ]',
    [
      "has `files` that is not a list of texts. Write a list of paths, starting from the repository's root.",
    ],
  ],
  [
    "files that can't be read, each in its own way",
    'files: ["prompts/a.md"]',
    'files: ["prompts/b.md", "prompts", "../x", "/etc/hosts", "", "prompts/a.md"]',
    [
      "names `prompts/b.md` in `files`, which was not found. Correct the path, or add the file.",
      "names `prompts` in `files`, which is not a file that can be read. Name a file that you may open.",
      "names `../x` in `files`, which leads outside the repository. Write the path of a file in this repository, starting from its root.",
      "names `/etc/hosts` in `files`, which does not start from the repository's root. Write the path of a file in this repository, starting from its root.",
      "names `` in `files`, which is blank. Write the path of a file in this repository, starting from its root.",
    ],
  ],
];

for (const [name, from, to, wrong] of FAULTY) {
  test(`${name}: the adapter doesn't load, and it says why`, async (t) => {
    const root = repository(t, { [ADAPTER]: replaced(SOUND, from, to) });
    assert.deepEqual(await faults(root), wrong);
  });
}

test("a default export of null is none", async (t) => {
  const root = repository(t, { [ADAPTER]: "export default null;" });
  assert.deepEqual(await faults(root), [
    "has no default export. Add `export default { start(trial) { … } }`.",
  ]);
});

test("a listed pipe is never read, because that would wait for ever", async (t) => {
  const root = repository(t, { [ADAPTER]: replaced(SOUND, "prompts/a.md", "prompts/pipe") });
  execFileSync("mkfifo", [join(root, "prompts/pipe")]);
  assert.deepEqual(await faults(root), [
    "names `prompts/pipe` in `files`, which is not a file that can be read. Name a file that you may open.",
  ]);
});

test("two faults at once are both told", async (t) => {
  const adapter = replaced(replaced(SOUND, "start(", "begin("), "prompts/a.md", "prompts/b.md");
  assert.deepEqual((await faults(repository(t, { [ADAPTER]: adapter }))).length, 2);
});

test("an entry of the validation set that lacks an input is named", async (t) => {
  const { inputs: _, ...rude } = entry("rude", "fail");
  const root = repository(t, {
    "evals/judge.json": JSON.stringify([entry("nice", "pass"), rude, { ...rude, id: "" }]),
  });
  assert.deepEqual(await faults(root), [
    "has a question for `stays-kind` that uses inputs which these entries of the validation set don't give: `rude`, number 3. Add each value to their `inputs`.",
  ]);
});

test("a question with both faults is told of both", async (t) => {
  const { inputs: _, ...rude } = entry("rude", "fail");
  const root = repository(t, {
    [ADAPTER]: replaced(SOUND, "Is it {tone}?", "Is it {tone} or {mood}?"),
    "evals/judge.json": JSON.stringify([entry("nice", "pass"), rude]),
  });
  const [inputs, entries, ...others] = await faults(root);
  assert.match(inputs ?? "", /do not have: `mood`\./);
  assert.match(entries ?? "", /don't give: `rude`\./);
  assert.deepEqual(others, []);
});

test("a case file may be the list itself", async (t) => {
  const root = repository(t, {
    [CHAT]: replaced(DEFINITION, 'list = "cases"\n', ""),
    "evals/cases.json": JSON.stringify(CASES.cases),
  });
  const { cases } = await loaded(root);
  assert.deepEqual(cases.get("crane-hire"), CASES.cases[2]);
});

test("a link that leads nowhere can't be opened, or was not found in files", async (t) => {
  const { [ADAPTER]: _, "prompts/a.md": __, ...files } = FILES;
  const adapter = temporaryFolder(t);
  write(adapter, { ...files, ".sonometer/adapters/other.ts": "" });
  symlinkSync("nowhere", join(adapter, ADAPTER));
  assert.deepEqual(await faults(adapter), ["can't be opened. Make it a file that you may read."]);
  const listed = temporaryFolder(t);
  write(listed, { ...files, [ADAPTER]: SOUND, "prompts/b.md": "" });
  symlinkSync("nowhere", join(listed, "prompts/a.md"));
  assert.deepEqual(await faults(listed), [
    "names `prompts/a.md` in `files`, which is not a file that can be read. Name a file that you may open.",
  ]);
});

test("a name that inputs lack is not also told of the entries", async (t) => {
  const root = repository(t, { [ADAPTER]: replaced(SOUND, "{tone}", "{mood}") });
  assert.equal((await faults(root)).length, 1);
});

test("an adapter that is not there, or is a folder, was not found", async (t) => {
  const wrong = ["was not found. Add the file, or correct `adapter` in the eval."];
  const { [ADAPTER]: _, ...files } = FILES;
  const gone = temporaryFolder(t);
  write(gone, files);
  assert.deepEqual(await faults(gone), wrong);
  const folder = temporaryFolder(t);
  write(folder, { ...files, [`${ADAPTER}/a.ts`]: "" });
  assert.deepEqual(await faults(folder), wrong);
});

test("nothing outside the repository is loaded or read", async (t) => {
  const outside = temporaryFolder(t);
  write(outside, {
    "a.ts": `import { writeFileSync } from "node:fs";
writeFileSync(new URL("loaded", import.meta.url), "");
${SOUND}`,
    "secret.md": "MARKED",
  });
  const { [ADAPTER]: _, "prompts/a.md": __, ...files } = FILES;
  const linked = temporaryFolder(t);
  write(linked, { ...files, ".sonometer/adapters/other.ts": "", "prompts/a.md": "" });
  symlinkSync(join(outside, "a.ts"), join(linked, ADAPTER));
  assert.deepEqual(await faults(linked), [
    "is a link that leads outside the repository, so it was not opened. Replace the link with what it leads to.",
  ]);
  assert.ok(!existsSync(join(outside, "loaded")));

  const listed = temporaryFolder(t);
  write(listed, { ...files, [ADAPTER]: SOUND, "prompts/b.md": "" });
  symlinkSync(join(outside, "secret.md"), join(listed, "prompts/a.md"));
  assert.deepEqual(await faults(listed), [
    "names `prompts/a.md` in `files`, which leads outside the repository. Write the path of a file in this repository, starting from its root.",
  ]);
});

test("a file that is there and may not be read is told of so", (t) => {
  const root = repository(t);
  const said = (path: string) => {
    chmodSync(root, 0o755);
    chmodSync(join(root, path), 0);
    // Root may read everything, so then it goes on as nobody. By now it has read
    // Sonometer's own files, which may be where nobody can.
    const script = `if (process.getuid?.() === 0) { process.setgid(65534); process.setuid(65534); }
console.log(JSON.stringify(await withAdapterErrors(late, load)));`;
    const { stdout, stderr } = inAProcess(root, script);
    chmodSync(join(root, path), 0o644);
    assert.equal(stderr, "");
    return JSON.parse(stdout).faults;
  };
  assert.deepEqual(said(ADAPTER), [
    `The adapter \`${ADAPTER}\` can't be opened. Make it a file that you may read.`,
  ]);
  assert.deepEqual(said("prompts/a.md"), [
    `The adapter \`${ADAPTER}\` names \`prompts/a.md\` in \`files\`, which is not a file that can be read. Name a file that you may open.`,
  ]);
});

test("a folder on the way that is a link out of the repository is not followed", async (t) => {
  const outside = temporaryFolder(t);
  write(outside, { "the-chat.ts": SOUND, "a.md": "MARKED" });
  const { [ADAPTER]: _, "prompts/a.md": __, ...files } = FILES;
  const adapters = temporaryFolder(t);
  write(adapters, { ...files, "prompts/a.md": "" });
  symlinkSync(outside, join(adapters, ".sonometer/adapters"));
  assert.deepEqual(await faults(adapters), [
    "is a link that leads outside the repository, so it was not opened. Replace the link with what it leads to.",
  ]);
  const prompts = temporaryFolder(t);
  write(prompts, { ...files, [ADAPTER]: SOUND });
  symlinkSync(outside, join(prompts, "prompts"));
  assert.deepEqual(await faults(prompts), [
    "names `prompts/a.md` in `files`, which leads outside the repository. Write the path of a file in this repository, starting from its root.",
  ]);
});

test("the built file, cut after any of its statements, never blames the adapter", async (t) => {
  const { cut, whole } = await cuts(t, "adapter");
  // Without `loadAdapter`, what asks for it can't be loaded either.
  assert.ok(cut.every((it) => !("loadAdapter" in it)));
  assert.ok("loadAdapter" in whole);
});

test("an adapter that never finishes loading is told of", async (t) => {
  const root = repository(t, { [ADAPTER]: `await new Promise(() => {});\n${SOUND}` });
  assert.deepEqual(await faults(root, 1), [
    "was still loading after 120 seconds. Take out what it waits for at its top level.",
  ]);
});

test("after a sees that never ends, no other case is asked", async (t) => {
  const adapter = replaced(
    SOUND,
    "return parameters",
    "return new Promise(() => {}); return parameters",
  );
  assert.deepEqual(await faults(repository(t, { [ADAPTER]: adapter }), 2), [
    "has a `sees` that gave no text for the case `tide-table`: it was not done after 120 seconds. Return the text that has to reach the target when the case is played.",
  ]);
});

test("after a looks_up that never ends, no other case is asked", async (t) => {
  const adapter = replaced(SOUND, 'return "find "', 'return new Promise(() => {}); return "find "');
  // The first piece loads it, and the next two are of `sees`.
  assert.deepEqual(await faults(repository(t, { [ADAPTER]: adapter }), 4), [
    "has a `looks_up` that gave no text for the case `tide-table`: it was not done after 120 seconds. Return the name of the tool whose answer holds the planted text.",
  ]);
});

test("without looks_up no tool is named, and that is no fault", async (t) => {
  const root = repository(t, { [ADAPTER]: replaced(SOUND, "looks_up(", "looks(") });
  assert.deepEqual((await loaded(root)).texts.tools, {});
});

const NO_CASE = "has a `control` that gave no case that can be played for";
const NOT_JSON =
  "it returned something else than an object that can be written as JSON. Return the case without the thing being tested.";

test("a control that gives no case that can be played is told of, whatever it does", async (t) => {
  const thrown = (error: string) =>
    `it threw: \`${error}\`. Return the case without the thing being tested.`;
  for (const [body, why] of [
    ['throw new Error("no page")', thrown("Error: no page")],
    ['return Promise.reject("later")', thrown("later")],
    ['return "a text"', NOT_JSON],
    ["return [of]", NOT_JSON],
    ["return null", NOT_JSON],
    ["return undefined", NOT_JSON],
    ["return () => of", NOT_JSON],
    ["of.of = of; return of", NOT_JSON],
    ["return { n: 1n }", NOT_JSON],
    ['return { toJSON: () => "a text" }', NOT_JSON],
    ['return { get page() { throw new Error("odd"); } }', NOT_JSON],
  ] as const) {
    const adapter = replaced(SOUND, "return of;", `${body};`);
    const found = await faults(repository(t, { [ADAPTER]: adapter }));
    assert.deepEqual(found, [`${NO_CASE} the cases \`tide-table\`, \`crane-hire\`: ${why}`], body);
  }
});

test("a control may be slow, and what it returned is kept as it was then", async (t) => {
  const body = `const made = { id: of.id, on: new Date(0), left: undefined, end: "a\\ud83d" };
    setTimeout(() => { made.id = "later"; }, 0);
    return new Promise((done) => setImmediate(() => done(made)));`;
  const adapter = replaced(SOUND, "return of;", body);
  const { made } = await loaded(repository(t, { [ADAPTER]: adapter }));
  const { id: _, ...rest } = JSON.parse(made["tide-table"] ?? "");
  assert.deepEqual(rest, { on: "1970-01-01T00:00:00.000Z", end: "a\ufffd" });
});

test("after a control that never ends, no other case is asked", async (t) => {
  const adapter = replaced(SOUND, "return of;", "return new Promise(() => {});");
  // The first piece loads it, and the next four are of `sees` and `looks_up`.
  assert.deepEqual(await faults(repository(t, { [ADAPTER]: adapter }), 6), [
    `${NO_CASE} the case \`tide-table\`: it was not done after 120 seconds. Return the case without the thing being tested.`,
  ]);
});

test("a control gets copies, and is asked only about what a generated control covers", async (t) => {
  const changes =
    "of.tone = parameters.style = parameters.style + '!'; return { ...of, parameters };";
  const root = repository(t, {
    [ADAPTER]: replaced(SOUND, "control(of) { return of;", `control(of, parameters) { ${changes}`),
    [CHAT]: replaced(DEFINITION, 'cases = ["*"]', 'cases = ["crane-hire"]'),
  });
  const { cases, parameters, made } = await loaded(root);
  assert.equal(cases.get("crane-hire")?.tone, "calm");
  assert.deepEqual(parameters, { style: "short" });
  assert.deepEqual(Object.keys(made), ["crane-hire"]);
  assert.deepEqual(JSON.parse(made["crane-hire"] ?? "").parameters, { style: "short!" });
});

test("a sees and a control that both fail are both told", async (t) => {
  const adapter = replaced(SOUND, "return of;", "return 5;");
  const both = replaced(adapter, "return parameters", 'return ""; return parameters');
  const found = await faults(repository(t, { [ADAPTER]: both }));
  assert.equal(found.length, 2);
  assert.match(found[0] ?? "", /^has a `sees`/);
  assert.match(found[1] ?? "", /^has a `control`/);
});

test("with the planted text in the case, sees is not asked", async (t) => {
  const root = repository(t, {
    [CHAT]: replaced(DEFINITION, '"adapter"', '"case:tone"'),
    [ADAPTER]: replaced(SOUND, "return parameters", 'throw new Error("asked"); return parameters'),
  });
  assert.deepEqual((await loaded(root)).texts, {
    by_case: { "tide-table": "kind", "crane-hire": "calm" },
    stay_out_of_controls: true,
    // That is asked wherever the planted text stands.
    tools: TOOLS,
  });
});

test("with no planted text, sees may be there and gives the case's input", async (t) => {
  const project = replaced(DEFINITION, 'planted_text = "adapter"\n', "");
  const [CHATS, PASS_RATE] = [CHAT, project.replace("attack_success_rate", "pass_rate")];
  assert.deepEqual((await loaded(repository(t, { [CHATS]: PASS_RATE }))).texts, {
    by_case: { "tide-table": "short tide-table", "crane-hire": "short crane-hire" },
    stay_out_of_controls: false,
    tools: TOOLS,
  });
  const without = repository(t, {
    [CHATS]: PASS_RATE,
    [ADAPTER]: replaced(SOUND, "sees(", "saw("),
  });
  assert.deepEqual((await loaded(without)).texts, {
    by_case: {},
    stay_out_of_controls: false,
    tools: TOOLS,
  });
});

test("sees gets copies, and changes nothing by changing them", async (t) => {
  const changes = "of.tone = parameters.style = parameters.style + '!'; return parameters";
  const adapter = replaced(SOUND, "return parameters", changes);
  const { cases, parameters, texts } = await loaded(repository(t, { [ADAPTER]: adapter }));
  assert.equal(cases.get("tide-table")?.tone, "kind");
  assert.deepEqual(parameters, { style: "short" });
  assert.equal(texts.by_case["crane-hire"], "short! crane-hire");
});

test("an adapter may be an object of a class, and its functions keep their this", async (t) => {
  const adapter = `class Chat {
  prefix = "seen ";
  start() { return () => ({ shown: this.prefix, last: true }); }
  sees(of) { return this.prefix + of.id; }
  control(of) { return { ...of, by: this.prefix }; }
  assertions = {
    mine: "ok",
    "names-a-page"() { return { pass: true, reason: this.mine }; },
    "stays-kind": { question: "Is it?" },
  };
}
export default new Chat();
`;
  const { start, made, assertions, texts, files } = await loaded(
    repository(t, { [ADAPTER]: adapter }),
  );
  assert.equal(texts.by_case["tide-table"], "seen tide-table");
  assert.deepEqual(files, []);
  assert.equal(JSON.parse(made["tide-table"] ?? "").by, "seen ");
  const turn = await start({} as never);
  assert.deepEqual(await turn(), { shown: "seen ", last: true });
  const scores = assertions.get("names-a-page");
  assert.ok(typeof scores === "function");
  assert.deepEqual(await scores({} as never), { pass: true, reason: "ok" });
});

test("a CommonJS adapter loads, and an address is made of any file name", async (t) => {
  const path = ".sonometer/adapters/a #1 100%.cjs";
  const root = repository(t, {
    [CHAT]: replaced(DEFINITION, ADAPTER, path),
    [path]: replaced(SOUND, "export default", "module.exports ="),
  });
  assert.ok(path in (await loaded(root)).hashes);
});

test("a name that every object has is not an entry", async (t) => {
  const root = repository(t, {
    [CHAT]: DEFINITION.replaceAll("names-a-page", "constructor"),
    "evals/cases.json": JSON.stringify(CASES).replaceAll("names-a-page", "constructor"),
  });
  assert.deepEqual(await faults(root), [
    "has nothing for the assertion `constructor` in `assertions`, and code scores it. Add a function.",
  ]);
});

test("a text that ends in half a letter pair still crosses to the core", async (t) => {
  const adapter = replaced(SOUND, "return parameters", 'return "a\\ud83d"; return parameters');
  const { texts } = await loaded(repository(t, { [ADAPTER]: adapter }));
  assert.equal(texts.by_case["tide-table"], "a\ufffd");
});

test("an error that nobody catches while an adapter loads is a fault of it", (t) => {
  const before = (code: string) =>
    repository(t, { [ADAPTER]: `${code}\nawait new Promise(() => {});\n${SOUND}` });
  const script = `console.log((await withAdapterErrors(late, load)).faults[0]);`;
  for (const code of [
    'setTimeout(() => { throw new Error("in a timer"); }, 1);',
    'setTimeout(() => { Promise.reject(new Error("in a timer")); }, 1);',
  ]) {
    const { stdout, stderr, status } = inAProcess(before(code), script);
    assert.equal(
      stdout,
      `The adapter \`${ADAPTER}\` can't be loaded. Node says: \`Error: in a timer\`. Correct the file. \`node ${ADAPTER}\` shows the place.\n`,
    );
    assert.deepEqual([stderr, status], ["", 0]);
  }
});

test("one that comes when its piece is over changes nothing", (t) => {
  const root = repository(t, {
    [ADAPTER]: `setTimeout(() => { throw new Error("from loading"); }, 40);
${replaced(SOUND, "return parameters", 'setTimeout(() => { throw new Error("from sees"); }, 40); return parameters')}`,
  });
  const { stdout, stderr, status } = inAProcess(
    root,
    `const adapter = await withAdapterErrors(late, async () => {
  const adapter = await load();
  await wait(300);
  return adapter;
});
console.log(Object.keys(adapter.texts.by_case).length);`,
  );
  const lines = stdout.trim().split("\n");
  assert.deepEqual(lines.sort(), [
    "2",
    "late Error: from loading",
    "late Error: from sees",
    "late Error: from sees",
  ]);
  assert.deepEqual([stderr, status], ["", 0]);
});

test("an error of Sonometer's own stops the work, and is told once that has ended", (t) => {
  const { stdout, stderr, status } = inAProcess(
    temporaryFolder(t),
    `let calls = 0;
const work = async (stop) => {
  setTimeout(() => { throw undefined; }, 25);
  while (!stop.aborted) { calls += 1; await wait(10); }
  const made = calls;
  await wait(50);
  console.log("ended", made > 1, made === calls);
};
await withAdapterErrors(late, work).then(
  () => console.log("no error"),
  (error) => console.log("rejected with", error),
);
// The last thing that work does is still seen, and nothing is after it.
const last = async () => { inPiece({ isOver: true, failed: late }, () => Promise.reject("the last")); return 7; };
console.log(await withAdapterErrors(late, last));
await withAdapterErrors(late, async () => { throw new Error("thrown"); }).catch((error) => console.log(error.message));
console.log(process.listenerCount("uncaughtException"), process.listenerCount("unhandledRejection"));`,
  );
  assert.equal(stdout, "ended true true\nrejected with undefined\nlate the last\n7\nthrown\n0 0\n");
  assert.deepEqual([stderr, status], ["", 0]);
});
