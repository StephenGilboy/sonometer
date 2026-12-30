import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
  chmodSync,
  cpSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { homedir } from "node:os";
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

/** What the skill `run-an-eval` says that the example comes to with a script. */
const SKILL = readFileSync(
  join(REPOSITORY, "packages/sonometer/skills/run-an-eval/SKILL.md"),
  "utf8",
);
/** @param {string} script @returns {RegExp} */
const COUNTS = (script) => {
  const [, counts] =
    new RegExp(`With \`${script}\` it gives (.*? incomplete)\\.`).exec(SKILL) ?? [];
  assert.match(counts ?? "", /^\d+ passed, \d+ failed, 0 incomplete$/);
  return new RegExp(`^Trials: ${counts}\\.$`, "m");
};

/** @type {[string, string[]][]} */
const INSTALLERS = [
  ["npm", ["install", "--offline"]],
  ["pnpm", ["add", "--offline", "--store-dir", "../home/store"]],
];
for (const [program, args] of INSTALLERS) {
  test(`${program} installs the packed file with no network, and every command works`, (t) => {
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
    const written = sonometer("init");
    for (const skill of ["write-an-eval", "run-an-eval"]) {
      assert.ok(written.includes(`\n  .sonometer/skills/${skill}/SKILL.md\n`), skill);
    }
    assert.ok(existsSync(join(folder, "node_modules/sonometer/types/adapter.d.ts")));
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
    const id = "the-chat/planted-text";
    const page = sonometer("run", id, "--dry");
    assert.match(page, COUNTS("comply"));
    const [made = ""] = readdirSync(join(folder, ".sonometer/results", id));
    const again = sonometer("report", id, "--run", made);
    assert.match(again, COUNTS("comply"));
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

  // The example, as the two skills show it, is an eval that plays here.
  for (const name of ["write-an-eval", "run-an-eval"]) {
    const skill = readFileSync(join(folder, `.sonometer/skills/${name}/SKILL.md`), "utf8");
    const shown = [...skill.matchAll(/^`(\S+)`.*\n\n```\w+\n([\s\S]*?)^```$/gm)];
    assert.ok(shown.length > 0);
    for (const [, path = "", text = ""] of shown) {
      mkdirSync(join(folder, path, ".."), { recursive: true });
      writeFileSync(join(folder, path), text);
    }
  }
  assert.equal(judge(folder, command).verdict, "pass");
  for (const script of ["comply", "refuse"]) {
    const args = ["run", "the-chat/planted-text", "--dry", "--script", script];
    const played = run(folder, "node_modules/.bin/sonometer", ...args);
    assert.equal(played.status, 0, played.output);
    assert.match(played.stdout, COUNTS(script));
  }
});

test("the person's npm settings and a project above don't change the kit", (t) => {
  const above = temporaryFolder(t);
  const project = '{ "name": "above", "workspaces": ["**"] }\n';
  writeFileSync(join(above, "package.json"), project);
  const home = temporaryFolder(t);
  const settings = ["location=global", `prefix=${join(home, "global")}`, "bin-links=false"];
  writeFileSync(join(home, ".npmrc"), `${settings.join("\n")}\n`);
  const system = join(home, "system");
  writeFileSync(system, "package-lock=false\n");
  const script = `import { kit } from ${JSON.stringify(join(REPOSITORY, "scripts/kit.mjs"))};
    kit(${JSON.stringify(REPOSITORY)}, process.env.KIT);`;
  /** @param {string} folder @param {NodeJS.ProcessEnv} env */
  const make = (folder, env) => {
    const { status, stderr } = spawnSync(
      process.execPath,
      ["--input-type=module", "--eval", script],
      { cwd: above, encoding: "utf8", env: { ...process.env, KIT: folder, ...env } },
    );
    assert.equal(status, 0, stderr);
    /** @type {[string, string][]} */
    const files = filesIn(folder).map((file) => [
      file.slice(folder.length),
      readFileSync(file, "latin1"),
    ]);
    return files.sort();
  };
  const plain = make(join(temporaryFolder(t), "kit"), {});
  const set = make(join(above, "own/kit"), {
    // cargo still needs the real one.
    ...{ CARGO_HOME: process.env.CARGO_HOME ?? join(homedir(), ".cargo") },
    ...{ RUSTUP_HOME: process.env.RUSTUP_HOME ?? join(homedir(), ".rustup") },
    ...{ HOME: home, npm_config_globalconfig: system, NODE_ENV: "production" },
    ...{ npm_config_dry_run: "true", NPM_CONFIG_WORKSPACE: "other", npm_config_omit: "dev" },
  });
  assert.ok(plain.some(([file]) => file === "/package-lock.json"));
  assert.deepEqual(set, plain);
  assert.ok(existsSync(join(above, "own/kit/node_modules/.bin/sonometer")));
  assert.deepEqual(readdirSync(above).sort(), ["own", "package.json"]);
  assert.equal(readFileSync(join(above, "package.json"), "utf8"), project);
  assert.ok(!existsSync(join(home, "global")));
});

test("a folder that a session could leave, or that holds something, is refused", (t) => {
  const folder = temporaryFolder(t);
  const inside = /^That folder is inside this repository/;
  symlinkSync(REPOSITORY, join(folder, "link"));
  for (const path of ["", "kit", "packages/kit/deep"]) {
    assert.match(unfit(REPOSITORY, join(REPOSITORY, path)) ?? "", inside);
    assert.match(unfit(REPOSITORY, join(folder, "link", path)) ?? "", inside);
  }
  // Its name only starts like this repository's.
  assert.doesNotMatch(unfit(REPOSITORY, `${REPOSITORY}-kit`) ?? "", inside);
  assert.equal(unfit(REPOSITORY, folder), "That folder isn't empty.");
  mkdirSync(join(folder, "own/empty"), { recursive: true });
  assert.equal(unfit(REPOSITORY, join(folder, "own/empty")), undefined);
  // A kit beside another one, whether its folder is there or not.
  const beside = /^The folder above that one holds something else/;
  mkdirSync(join(folder, "two/kit"), { recursive: true });
  mkdirSync(join(folder, "two/other"));
  assert.match(unfit(REPOSITORY, join(folder, "two/kit")) ?? "", beside);
  assert.match(unfit(REPOSITORY, join(folder, "two/new")) ?? "", beside);
  assert.throws(() => kit(REPOSITORY, join(folder, "two/new")), { message: beside });
  assert.ok(!existsSync(join(folder, "two/new")));
  mkdirSync(join(folder, "clone/.git"), { recursive: true });
  const cloned = /^That folder is inside a git repository, .*clone, /;
  assert.match(unfit(REPOSITORY, join(folder, "clone/kit")) ?? "", cloned);
  assert.match(unfit(REPOSITORY, join(folder, "clone/a/b/kit")) ?? "", cloned);
  // Both are looked for where a link leads.
  mkdirSync(join(folder, "links/a"), { recursive: true });
  mkdirSync(join(folder, "links/b"));
  symlinkSync(join(folder, "clone/a"), join(folder, "links/a/kit"));
  mkdirSync(join(folder, "clone/a"));
  assert.match(unfit(REPOSITORY, join(folder, "links/a/kit")) ?? "", cloned);
  symlinkSync(join(folder, "two/kit"), join(folder, "links/b/kit"));
  assert.match(unfit(REPOSITORY, join(folder, "links/b/kit")) ?? "", beside);
  // A link that leads nowhere is the person's, and stays.
  mkdirSync(join(folder, "nowhere"));
  symlinkSync("gone", join(folder, "nowhere/kit"));
  for (const path of ["nowhere/kit", "nowhere/kit/deep"]) {
    assert.equal(unfit(REPOSITORY, join(folder, path)), "There is a file in the way.");
  }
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

const asRoot = process.getuid?.() === 0 ? "root may open every folder" : false;
test("a folder that the person may not open is refused", { skip: asRoot }, (t) => {
  const folder = join(temporaryFolder(t), "own");
  mkdirSync(folder);
  for (const mode of [0o000, 0o300, 0o500]) {
    chmodSync(folder, mode);
    for (const path of [folder, join(folder, "kit")]) {
      assert.match(unfit(REPOSITORY, path) ?? "", /^That folder can't be opened/);
    }
  }
});

test("the page names what the skill's example is called", () => {
  const page = readFileSync(join(REPOSITORY, "development/cold-agent.md"), "utf8");
  const skill = join(REPOSITORY, "packages/sonometer/skills/write-an-eval/SKILL.md");
  const example = readFileSync(skill, "utf8").split("\n## The example\n")[1] ?? "";
  for (const name of ["model-a", "the-chat", "harbour-desk"]) {
    assert.ok(page.includes(`\`${name}\``) && example.includes(`"${name}"`), name);
  }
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
