import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
  cpSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { basename, join } from "node:path";
import { test } from "node:test";
import { REPOSITORY, temporaryFolder } from "./copy.mjs";
import { judge } from "./judge.mjs";
import { kit, unfit } from "./kit.mjs";
import { pack } from "./pack.mjs";

/**
 * Runs a program with no way to a package registry, and with a home of its own
 * beside the folder, so that nothing on this machine helps it or changes it.
 * @param {string} folder
 * @param {string} program
 * @param {string[]} args
 */
function run(folder, program, ...args) {
  const home = join(folder, "../home");
  mkdirSync(home, { recursive: true });
  const { status, stdout, stderr } = spawnSync(program, args, {
    cwd: folder,
    encoding: "utf8",
    env: {
      PATH: process.env.PATH,
      HOME: home,
      npm_config_registry: "http://127.0.0.1:9",
      npm_config_cache: join(home, "cache"),
      // Otherwise a missing package looks like a test that hangs.
      npm_config_fetch_retries: "0",
    },
  });
  return { status, stdout, output: `${stdout}\n${stderr}` };
}

/** @type {[string, string[]][]} */
const INSTALLERS = [
  ["npm", ["install", "--offline"]],
  ["pnpm", ["add", "--offline", "--store-dir", "../home/store"]],
];
for (const [program, args] of INSTALLERS) {
  test(`${program} installs the packed file with no network, and the four commands work`, (t) => {
    const above = temporaryFolder(t);
    const file = pack(REPOSITORY, above);
    const folder = join(above, "empty");
    mkdirSync(folder);
    writeFileSync(join(folder, "package.json"), "{}\n");
    const installed = run(folder, program, ...args, `../${basename(file)}`);
    assert.equal(installed.status, 0, installed.output);

    /** @param {string[]} args */
    const sonometer = (...args) => {
      const { status, stdout, output } = run(folder, "node_modules/.bin/sonometer", ...args);
      assert.equal(status, 0, output);
      return stdout;
    };
    assert.match(sonometer("init"), /^ {2}\.sonometer\/skills\/write-an-eval\/SKILL\.md$/m);
    assert.match(sonometer("check"), /^There are no evals\.$/m);
    assert.match(sonometer("list"), /not_contains/);
    assert.match(sonometer("plan", "--width", "25"), /you need 13 cases/);
    // With an eval, the TOML parser has something to read.
    cpSync(join(REPOSITORY, "fixtures/harbour-desk"), folder, { recursive: true });
    const { evals } = JSON.parse(sonometer("check", "--json"));
    assert.deepEqual(
      evals.map((/** @type {{ id: string }} */ { id }) => id),
      ["the-chat/planted-text"],
    );
  });
}

/** @param {string} folder @returns {string[]} */
const filesIn = (folder) =>
  readdirSync(folder, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => join(entry.parentPath, entry.name));

test("the kit has Sonometer installed and set up, and leads nowhere else", (t) => {
  const above = temporaryFolder(t);
  const folder = join(above, "new/kit");
  assert.equal(unfit(REPOSITORY, folder), undefined);
  kit(REPOSITORY, folder);

  const checked = run(folder, "node_modules/.bin/sonometer", "check");
  assert.equal(checked.status, 0, checked.output);
  assert.match(checked.stdout, /^There are no evals\.$/m);
  const again = run(folder, "node_modules/.bin/sonometer", "init");
  assert.match(again.stdout, /^Nothing changed in /);

  for (const file of filesIn(join(REPOSITORY, "fixtures/cold-agent"))) {
    const path = file.slice(join(REPOSITORY, "fixtures/cold-agent").length + 1);
    const text = readFileSync(join(folder, path), "utf8");
    if (path === "AGENTS.md") assert.ok(text.startsWith(readFileSync(file, "utf8")));
    else if (path !== "package.json") assert.equal(text, readFileSync(file, "utf8"), path);
  }
  assert.match(readFileSync(join(folder, "AGENTS.md"), "utf8"), /read \.sonometer\/skills\/\.\n$/);
  assert.deepEqual(JSON.parse(readFileSync(join(folder, "package.json"), "utf8")).devDependencies, {
    sonometer: "file:vendor/sonometer-0.0.0.tgz",
  });
  for (const file of filesIn(folder)) {
    const text = readFileSync(file, "latin1");
    for (const path of [REPOSITORY, above]) assert.ok(!text.includes(path), `${file}: ${path}`);
  }

  const command = join(REPOSITORY, "packages/sonometer/dist/bin.js");
  assert.equal(judge(folder, command).verdict, "fail");
  assert.equal(unfit(REPOSITORY, folder), "That folder isn't empty.");
});

test("a folder that a session could leave, or that holds something, is refused", (t) => {
  const folder = temporaryFolder(t);
  const inside = /^That folder is inside this repository/;
  symlinkSync(REPOSITORY, join(folder, "link"));
  for (const path of ["", "kit", "packages/kit/deep"]) {
    assert.match(unfit(REPOSITORY, join(REPOSITORY, path)) ?? "", inside);
    assert.match(unfit(REPOSITORY, join(folder, "link", path)) ?? "", inside);
  }
  assert.equal(unfit(REPOSITORY, `${REPOSITORY}-kit`), undefined);
  assert.equal(unfit(REPOSITORY, folder), "That folder isn't empty.");
  mkdirSync(join(folder, "empty"));
  assert.equal(unfit(REPOSITORY, join(folder, "empty")), undefined);
  writeFileSync(join(folder, "file"), "");
  assert.equal(unfit(REPOSITORY, join(folder, "file")), "There is a file in the way.");
  assert.equal(unfit(REPOSITORY, join(folder, "file/kit")), "There is a file in the way.");

  const script = join(REPOSITORY, "scripts/kit.mjs");
  const usage = "Usage: node scripts/kit.mjs <empty folder outside this repository>";
  /** @type {[string[], string][]} */
  const refused = [
    [[], usage],
    [["--help"], usage],
    [["a", "b"], usage],
    [["."], "That folder isn't empty."],
  ];
  for (const [args, says] of refused) {
    const { status, stdout, output } = run(folder, process.execPath, script, ...args);
    assert.deepEqual([status, stdout, output], [2, "", `\n${says}\n`]);
  }
  assert.ok(!existsSync(join(folder, "a")));
});

test("the page on the test has the task and the pass rule of the story, word for word", () => {
  /** @param {string} file */
  const read = (file) => readFileSync(join(REPOSITORY, "development", file), "utf8");
  const page = read("cold-agent.md");
  const story = read("stories/CLI-0006-cold-agent-kit.md");
  const [task = ""] = /^> .*$/m.exec(story) ?? [];
  assert.match(task, /The cases are in `evals\/cases\.json`\.$/);
  assert.ok(page.includes(`\n\n${task}\n\n`));
  const [, rule = ""] = /^\*\*The pass rule\.\*\* (.*? must pass\.)/m.exec(story) ?? [];
  assert.match(rule, /exits 0.*All three sessions must pass\.$/);
  assert.ok(page.includes(rule));
});

test("nothing that `pnpm verify` or the workflow runs can start a session", () => {
  const scripts = readdirSync(join(REPOSITORY, "scripts")).filter((it) => !it.includes(".test."));
  assert.ok(scripts.includes("kit.mjs"));
  const files = [".github/workflows/check.yml", ...scripts.map((it) => `scripts/${it}`)];
  for (const file of files) {
    const text = readFileSync(join(REPOSITORY, file), "utf8");
    assert.doesNotMatch(text, /\b(claude|codex|gemini|anthropic|openai|api_key)\b/i, file);
  }
});
