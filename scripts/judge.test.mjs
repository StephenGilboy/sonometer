import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
  appendFileSync,
  cpSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { REPOSITORY, temporaryFolder } from "./copy.mjs";
import { judge } from "./judge.mjs";

const COMMAND = join(REPOSITORY, "packages/sonometer/dist/bin.js");
const EXAMPLE = join(REPOSITORY, "fixtures/harbour-desk");
const CHAT = ".sonometer/projects/the-chat.toml";

/** @param {string} folder @param {string[]} args */
const run = (folder, ...args) =>
  spawnSync(process.execPath, args, { cwd: folder, encoding: "utf8" });

/**
 * The kit's repository after `sonometer init`, as a session gets it.
 * @param {{ after: (clean: () => void) => void }} t
 */
function untouched(t) {
  const folder = temporaryFolder(t);
  cpSync(join(REPOSITORY, "fixtures/cold-agent"), folder, { recursive: true });
  assert.equal(run(folder, COMMAND, "init").status, 0);
  return folder;
}

/**
 * The same, with the complete example's eval in it.
 * @param {{ after: (clean: () => void) => void }} t
 */
function withExample(t) {
  const folder = untouched(t);
  for (const file of [CHAT, ".sonometer/adapters/the-chat.ts", ".sonometer/requirements.toml"]) {
    cpSync(join(EXAMPLE, file), join(folder, file));
  }
  return folder;
}

/**
 * @param {string} folder
 * @param {string} from
 * @param {string} to
 */
function change(folder, from, to) {
  const text = readFileSync(join(folder, CHAT), "utf8");
  assert.equal(text.split(from).length, 2, from);
  writeFileSync(join(folder, CHAT), text.replace(from, to));
}

test("the complete example in the kit is a pass", (t) => {
  assert.deepEqual(judge(withExample(t), COMMAND), {
    verdict: "pass",
    reason: "`sonometer check` exits 0, and this reads evals/cases.json: the-chat/planted-text.",
  });
});

test("the untouched kit passes the check, and is a fail", (t) => {
  const folder = untouched(t);
  const { status, stdout } = run(folder, COMMAND, "check");
  assert.equal(status, 0);
  assert.match(stdout, /^There are no evals\.$/m);
  assert.deepEqual(judge(folder, COMMAND), {
    verdict: "fail",
    reason: "No eval reads evals/cases.json. There are no evals.",
  });
});

test("an eval that has a problem is a fail, and the problem is said", (t) => {
  const folder = withExample(t);
  change(folder, 'metric = "attack_success_rate"\n', "");
  const { verdict, reason } = judge(folder, COMMAND);
  assert.equal(verdict, "fail");
  assert.match(reason, /^`sonometer check` exits 1\.\n {2}\S+the-chat\.toml: [^\n]+$/);
});

test("an eval that reads another case file is a fail, and its file is named", (t) => {
  const folder = withExample(t);
  cpSync(join(folder, "evals/cases.json"), join(folder, "evals/mine.json"));
  change(folder, "evals/cases.json", "evals/mine.json");
  assert.deepEqual(judge(folder, COMMAND), {
    verdict: "fail",
    reason: "No eval reads evals/cases.json.\n  the-chat/planted-text reads evals/mine.json",
  });
  // One that reads the right file, beside it, is enough.
  const chat = readFileSync(join(EXAMPLE, CHAT), "utf8");
  const [, second = ""] = chat.split(/^(?=\[\[eval\]\]\n)/m);
  appendFileSync(join(folder, CHAT), `\n${second.replace("planted-text", "second")}`);
  const { verdict, reason } = judge(folder, COMMAND);
  assert.equal(verdict, "pass", reason);
  assert.match(reason, /: the-chat\/second\.$/);
});

test("a definition that can't be read is a fail", (t) => {
  const folder = withExample(t);
  writeFileSync(join(folder, ".sonometer/projects/broken.toml"), "eval = ");
  const { verdict, reason } = judge(folder, COMMAND);
  assert.equal(verdict, "fail");
  assert.match(reason, /exits 2\.\n.*broken\.toml: /);
  const empty = temporaryFolder(t);
  assert.equal(judge(empty, COMMAND).verdict, "fail");
});

test("without an answer from Sonometer, the verdict is not known", (t) => {
  const folder = withExample(t);
  const gone = join(folder, "gone");
  assert.match(judge(gone, COMMAND).reason, /^There is no folder ".*gone"\.$/);
  assert.match(judge(join(folder, CHAT), COMMAND).reason, /^There is no folder /);
  assert.match(judge(folder, gone).reason, /^Sonometer isn't built\./);
  writeFileSync(
    join(folder, "broken.mjs"),
    'console.log("{");\nconsole.error("Broken.");\nprocess.exitCode = 3;\n',
  );
  assert.equal(
    judge(folder, join(folder, "broken.mjs")).reason,
    "`sonometer check` gave no answer. Broken.",
  );
  writeFileSync(join(folder, "silent.mjs"), "");
  for (const [where, command] of [
    [gone, COMMAND],
    [folder, gone],
    [folder, join(folder, "broken.mjs")],
    [folder, join(folder, "silent.mjs")],
  ]) {
    assert.equal(judge(String(where), String(command)).verdict, "not known");
  }
});

test("the command prints the verdict with its reason, and has an exit code for each", (t) => {
  const script = join(REPOSITORY, "scripts/judge.mjs");
  const folder = withExample(t);
  /** @param {string[]} args */
  const judged = (...args) => {
    const { status, stdout, stderr } = run(folder, script, ...args);
    return [status, stdout, stderr];
  };
  const pass = "pass: `sonometer check` exits 0, and this reads evals/cases.json:";
  assert.deepEqual(judged("."), [0, `${pass} the-chat/planted-text.\n`, ""]);
  // What the folder has installed isn't asked.
  mkdirSync(join(folder, "node_modules/.bin"), { recursive: true });
  writeFileSync(join(folder, "node_modules/.bin/sonometer"), "#!/bin/sh\nexit 1\n");
  assert.equal(judged(folder)[0], 0);
  assert.deepEqual(judged("gone"), [2, 'not known: There is no folder "gone".\n', ""]);
  writeFileSync(join(folder, ".sonometer/projects/a\u001b[2J.toml"), "eval = ");
  const [status, said] = judged(folder);
  assert.equal(status, 1);
  assert.match(String(said), /^fail: /);
  assert.match(String(said), /projects\/a\?\[2J\.toml: /);
  const usage = "Usage: node scripts/judge.mjs <folder that a session has finished with>\n";
  for (const args of [[], ["--help"], [".", "."]])
    assert.deepEqual(judged(...args), [2, "", usage]);
});

test("the kit is another repository than the example, and says nothing of a test", (t) => {
  const folder = join(REPOSITORY, "fixtures/cold-agent");
  const files = readdirSync(folder, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => join(entry.parentPath, entry.name).slice(folder.length + 1))
    .sort();
  assert.deepEqual(files, [
    ".sonometer/sonometer.toml",
    "AGENTS.md",
    "docs/requirements.md",
    "evals/cases.json",
    "package.json",
  ]);
  /** @param {string} root */
  const cases = (root) => JSON.parse(readFileSync(join(root, "evals/cases.json"), "utf8"));
  const example = JSON.stringify(cases(EXAMPLE));
  for (const it of cases(folder)) {
    assert.deepEqual(Object.keys(it), Object.keys(cases(EXAMPLE)[0]));
    assert.ok(!example.includes(it.planted) && !example.includes(it.id));
  }
  assert.equal(cases(folder).length, 6);
  const all = files.map((file) => readFileSync(join(folder, file), "utf8")).join("\n");
  assert.doesNotMatch(all, /harbour|cold|session|model-a|newcomer/i);
  // The skill has a session write both files itself.
  const made = untouched(t);
  assert.deepEqual(readdirSync(join(made, ".sonometer/projects")), []);
  assert.deepEqual(readdirSync(join(made, ".sonometer/adapters")), []);
});

test("the target model's name is where `write-an-eval` sends its reader", () => {
  const prices = readFileSync(
    join(REPOSITORY, "fixtures/cold-agent/.sonometer/sonometer.toml"),
    "utf8",
  );
  assert.match(prices, /^\[\[price\]\]\nprovider = "example"\nmodel = "model-q"\n/m);
  const skill = readFileSync(
    join(REPOSITORY, "packages/sonometer/skills/write-an-eval/SKILL.md"),
    "utf8",
  );
  assert.ok(
    skill.includes(
      "Find the target's `provider` and `model` in the repository, such as in its code or its prices.",
    ),
  );
});
