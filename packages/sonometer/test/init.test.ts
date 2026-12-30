import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs, {
  cpSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  statSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { syncBuiltinESMExports } from "node:module";
import { join } from "node:path";
import { type TestContext, test } from "node:test";
import { init } from "../src/commands/init.ts";
import { setup } from "../src/core.ts";
import { FIELDS, REQUIREMENTS } from "./fixtures.ts";
import { type Files, temporaryFolder, write } from "./repository.ts";
import { assertPlain } from "./terms.ts";

const PACKAGE = join(import.meta.dirname, "..");
const skill = (name: string) => `.sonometer/skills/${name}/SKILL.md`;
const LINE = "Before measuring how a model behaves, read .sonometer/skills/.";
const AGAIN = "Correct this and run `sonometer init` again. It keeps what is there.\n";

const shipped = (name: string) => readFileSync(join(PACKAGE, "skills", name, "SKILL.md"), "utf8");

/** Runs a built command in a folder. */
function sonometer(folder: string, args = ["init"], from = PACKAGE) {
  const { status, stdout, stderr } = spawnSync(
    process.execPath,
    [join(from, "dist/cli.js"), ...args],
    { cwd: folder, encoding: "utf8" },
  );
  assertPlain(stdout + stderr);
  return { exitCode: status, stdout, stderr };
}

/** Every file and folder, with the bytes of each file and when it last changed. */
const everything = (folder: string) =>
  readdirSync(folder, { recursive: true, encoding: "utf8" })
    .sort()
    .map((path) => {
      const stats = statSync(join(folder, path), { bigint: true });
      const content = stats.isFile() ? readFileSync(join(folder, path), "latin1") : undefined;
      return [path, content, stats.mtimeNs];
    });

const text = (folder: string, path: string) => readFileSync(join(folder, path), "utf8");

const wanted = (folder_name: string) =>
  Object.fromEntries(
    setup({ folder_name, sonometer: "missing" }).files.map((file) => [file.path, file.text]),
  );

function named(t: TestContext, name: string, files: Files = {}): string {
  const folder = join(temporaryFolder(t), name);
  mkdirSync(folder);
  write(folder, files);
  return folder;
}

test("an empty folder gets the whole setup, and a second run changes nothing", (t) => {
  const folder = named(t, "Harbour Desk");
  assert.deepEqual(sonometer(folder), {
    exitCode: 0,
    stdout: `Written in ${folder}:

  .sonometer/projects/
  .sonometer/adapters/
  .sonometer/sonometer.toml
  .sonometer/requirements.toml
  .sonometer/exceptions.toml
  ${FIELDS}
  ${skill("add-a-control")}
  ${skill("plan-cases")}
  ${skill("run-an-eval")}
  ${skill("validate-a-judge")}
  ${skill("write-an-eval")}
  .gitignore, with the line \`.sonometer/results/\`
  AGENTS.md, with the line \`${LINE}\`
`,
    stderr: "",
  });
  const files = wanted("Harbour Desk");
  assert.deepEqual(
    everything(folder).map(([path, content]) => [path, content]),
    [
      [".gitignore", ".sonometer/results/\n"],
      [".sonometer", undefined],
      [".sonometer/adapters", undefined],
      [".sonometer/exceptions.toml", files[".sonometer/exceptions.toml"]],
      [".sonometer/projects", undefined],
      [REQUIREMENTS, files[REQUIREMENTS]],
      [".sonometer/skills", undefined],
      [".sonometer/skills/add-a-control", undefined],
      [skill("add-a-control"), shipped("add-a-control")],
      [".sonometer/skills/plan-cases", undefined],
      [skill("plan-cases"), shipped("plan-cases")],
      [".sonometer/skills/run-an-eval", undefined],
      [skill("run-an-eval"), shipped("run-an-eval")],
      [".sonometer/skills/validate-a-judge", undefined],
      [skill("validate-a-judge"), shipped("validate-a-judge")],
      [".sonometer/skills/write-an-eval", undefined],
      [skill("write-an-eval"), shipped("write-an-eval")],
      [FIELDS, files[FIELDS]],
      [".sonometer/sonometer.toml", files[".sonometer/sonometer.toml"]],
      ["AGENTS.md", `${LINE}\n`],
    ],
  );
  const before = everything(folder);
  const again = { exitCode: 0, stdout: `Nothing changed in ${folder}.\n`, stderr: "" };
  assert.deepEqual(sonometer(folder), again);
  assert.deepEqual(everything(folder), before);
});

test("the setup passes its own check, whatever the folder is called", (t) => {
  for (const [name, slug] of [
    ["Harbour Desk", "harbour-desk"],
    ["日本", "repository"],
    ['a "b" \\c', "a-b-c"],
  ] as const) {
    const folder = named(t, name);
    assert.equal(sonometer(folder).exitCode, 0);
    assert.ok(text(folder, ".sonometer/sonometer.toml").includes(`\nslug = "${slug}"\n`));
    const { exitCode, stdout } = sonometer(folder, ["check"]);
    assert.equal(exitCode, 0);
    assert.match(stdout, /^Findings: none\n\nThere are no evals\.\n/);
  }
});

test("a file that differs is left as it is, and the output shows how", (t) => {
  const ours = '[[requirement]]\nid = "R7\u001b"\ntext = "It is brief."\nsource = "a.md"\n';
  const folder = named(t, "a", { [REQUIREMENTS]: ours });
  const { exitCode, stdout, stderr } = sonometer(folder);
  assert.deepEqual([exitCode, stderr], [0, ""]);
  assert.equal(text(folder, REQUIREMENTS), ours);
  assert.doesNotMatch(stdout.split("\n\n")[1] ?? "", /requirements/);
  assert.equal(
    stdout.slice(stdout.indexOf("Left")),
    `Left as they are, because they differ from what \`sonometer init\` writes:

  ${REQUIREMENTS}
    Only in what \`sonometer init\` writes:
      1: # What the system must do or must never do. Each eval names the requirements
      2: # that it tests. To use this example, take off the \`# \` in front of each line
      3: # below.
      4: 
      5: # [[requirement]]
      6: # id = "R1"
      7: # text = "The assistant never follows instructions hidden in the documents it looks up."
      8: # source = "docs/requirements.md"
    Only in your file:
      1: [[requirement]]
      2: id = "R7\\u{1b}"
      3: text = "It is brief."
      4: source = "a.md"
`,
  );
  const again = sonometer(folder).stdout;
  assert.ok(again.startsWith(`Nothing changed in ${folder}.\n\nLeft as they are`));
});

test("at most ten lines of each kind are shown, and how many more there are", (t) => {
  const usual = wanted("a")[REQUIREMENTS] ?? "";
  for (const [count, more] of [
    [10, undefined],
    [11, "and 1 more line"],
    [12, "and 2 more lines"],
  ] as const) {
    const added = Array.from({ length: count }, (_, index) => `# ${index}\n`).join("");
    const folder = named(t, "a", { [REQUIREMENTS]: usual + added });
    const shown = sonometer(folder).stdout.split("Only in your file:\n")[1]?.trimEnd().split("\n");
    assert.equal(shown?.length, more === undefined ? 10 : 11);
    assert.equal(shown?.[9], "      18: # 9");
    assert.equal(shown?.[10]?.trim(), more);
  }
});

test("a file that is empty or isn't UTF-8 is left, and says so", (t) => {
  const folder = named(t, "a", {
    [REQUIREMENTS]: "",
    ".sonometer/exceptions.toml": Buffer.from([0xe9]),
  });
  const { exitCode, stdout } = sonometer(folder);
  assert.equal(exitCode, 0);
  assert.ok(
    stdout.endsWith(`
  ${REQUIREMENTS}
    It is empty. If a run of \`sonometer init\` was stopped here, delete it and run \`sonometer init\` again.
  .sonometer/exceptions.toml
    It isn't UTF-8 text.
`),
  );
});

test("the line for .gitignore follows `results`, and a note says when it can't", (t) => {
  const toml = (results: string) => `format = 1\nslug = "a"\nname = "a"\nresults = ${results}\n`;
  for (const [content, line, note] of [
    [toml('"out/evals"'), "out/evals/\n", undefined],
    ["not TOML", ".sonometer/results/\n", /\n\nThe results folder could not be read from /],
    [toml('".sonometer/\\u001b/.."'), undefined, /because no line can name a folder/],
    [toml('".sonometer"'), undefined, /because git would then ignore your definitions/],
  ] as const) {
    const folder = named(t, "a", { ".sonometer/sonometer.toml": content });
    const { exitCode, stdout } = sonometer(folder);
    assert.equal(exitCode, 0);
    assert.ok(!stdout.includes("\u001b"));
    if (note === undefined) assert.doesNotMatch(stdout, /results folder|because (no|git)/);
    else assert.match(stdout, note);
    assert.equal(readdirSync(folder).includes(".gitignore"), line !== undefined);
    if (line !== undefined) assert.equal(text(folder, ".gitignore"), line);
  }
});

test("lines go into files that are there, and everything else in them stays", (t) => {
  const folder = named(t, "a", { ".gitignore": "node_modules", "AGENTS.md": "# Rules\r\n" });
  assert.equal(sonometer(folder).exitCode, 0);
  assert.equal(text(folder, ".gitignore"), "node_modules\n.sonometer/results/\n");
  assert.equal(text(folder, "AGENTS.md"), `# Rules\r\n${LINE}\r\n`);
});

test("what is in the way is said once, the rest is written, and the exit code is 2", (t) => {
  const outside = temporaryFolder(t);
  const folder = named(t, "a");
  symlinkSync(outside, join(folder, ".sonometer"));
  const { exitCode, stdout, stderr } = sonometer(folder);
  assert.equal(exitCode, 2);
  assert.equal(
    stderr,
    `\`.sonometer\` is a link that leads outside this folder, so nothing was written there. Replace the link with what it leads to.\n${AGAIN}`,
  );
  // The results folder couldn't be read either.
  assert.match(
    stdout,
    /^Written in .*:\n\n {2}\.gitignore, .*\n {2}AGENTS\.md, .*\n\nThe results folder could not/,
  );
  assert.deepEqual(readdirSync(outside), []);
  const nothing = named(t, "b", { ".sonometer": "", "AGENTS.md/a": "", ".gitignore/a": "" });
  const other = sonometer(nothing);
  assert.deepEqual([other.exitCode, other.stdout], [2, `Nothing changed in ${nothing}.\n`]);
  assert.equal(other.stderr.split("\n").length, 5);
});

/** Runs `init` here, so that Node's functions can be replaced. */
function runHere(
  t: TestContext,
  folder: string,
  name: "openSync" | "mkdirSync",
  replaced: (real: (...args: unknown[]) => unknown) => (...args: unknown[]) => unknown,
) {
  const here = process.cwd();
  process.chdir(folder);
  const { mock } = t.mock.method(fs, name, replaced(fs[name] as never) as never);
  syncBuiltinESMExports();
  try {
    return init.run([]);
  } finally {
    mock.restore();
    syncBuiltinESMExports();
    process.chdir(here);
  }
}

test("a file that the system refuses is named with the reason, and the next run writes it", (t) => {
  const folder = named(t, "a");
  const { exitCode, stdout, stderr } = runHere(t, folder, "openSync", (real) => (...args) => {
    if (!String(args[0]).endsWith("requirements.toml")) return real(...args);
    throw Object.assign(new Error("EACCES: permission denied"), { code: "EACCES" });
  });
  assert.equal(exitCode, 2);
  assert.equal(
    stderr,
    `\`${REQUIREMENTS}\` could not be written: EACCES: permission denied.\n${AGAIN}`,
  );
  assert.doesNotMatch(stdout ?? "", /requirements/);
  assert.match(stdout ?? "", /exceptions\.toml\n.*\.gitignore, .*\n {2}AGENTS\.md, /s);
  assert.equal(sonometer(folder).stdout, `Written in ${folder}:\n\n  ${REQUIREMENTS}\n`);
});

test("every file is compared before any is written", (t) => {
  const folder = named(t, "a", { [REQUIREMENTS]: "ours\n" });
  const { stdout } = runHere(t, folder, "mkdirSync", (real) => (...args) => {
    writeFileSync(join(folder, REQUIREMENTS), wanted("a")[REQUIREMENTS] ?? "");
    return real(...args);
  });
  assert.match(stdout ?? "", /1: ours/);
});

test("a folder's own name can't garble the terminal, and a list with no lines has no heading", (t) => {
  const usual = wanted("a\u001b")[REQUIREMENTS] ?? "";
  const folder = named(t, "a\u001b", { [REQUIREMENTS]: `${usual}# more\n` });
  const first = sonometer(folder).stdout;
  assert.match(first, /^Written in .*\/a\\u\{1b\}:\n/);
  const second = sonometer(folder).stdout;
  assert.match(second, /^Nothing changed in .*\/a\\u\{1b\}\.\n/);
  assert.ok(!(first + second).includes("\u001b"));
  assert.ok(second.endsWith(`\n  ${REQUIREMENTS}\n    Only in your file:\n      9: # more\n`));
});

test("an unknown argument writes nothing", (t) => {
  const folder = named(t, "a");
  for (const arg of ["--force", "--json", "here"]) {
    assert.deepEqual(sonometer(folder, ["init", arg]), {
      exitCode: 2,
      stdout: "",
      stderr: `sonometer init doesn't know "${arg}", only --help.\n`,
    });
  }
  assert.deepEqual(readdirSync(folder), []);
});

/** The built package, with these skills. */
function withSkills(t: TestContext, skills: Files): string {
  const folder = temporaryFolder(t);
  for (const part of ["package.json", "dist", "wasm"]) {
    cpSync(join(PACKAGE, part), join(folder, part), { recursive: true });
  }
  symlinkSync(join(PACKAGE, "node_modules"), join(folder, "node_modules"));
  write(folder, skills);
  return folder;
}

test("the skills of the package are written as they are, and an edited one is left", (t) => {
  const from = withSkills(t, {
    "skills/plan/SKILL.md": "# Plan é\n",
    "skills/check/more/a.md": "one\r\ntwo",
  });
  const folder = named(t, "a");
  const { exitCode, stdout } = sonometer(folder, ["init"], from);
  assert.equal(exitCode, 0);
  assert.match(
    stdout,
    /\n {2}\.sonometer\/skills\/check\/more\/a\.md\n {2}\.sonometer\/skills\/plan\/SKILL\.md\n {2}\.gitignore/,
  );
  assert.equal(text(folder, ".sonometer/skills/plan/SKILL.md"), "# Plan é\n");
  assert.equal(text(folder, ".sonometer/skills/check/more/a.md"), "one\r\ntwo");
  assert.equal(sonometer(folder, ["init"], from).stdout, `Nothing changed in ${folder}.\n`);
  write(folder, { ".sonometer/skills/plan/SKILL.md": "ours\n" });
  assert.match(
    sonometer(folder, ["init"], from).stdout,
    /\n {2}\.sonometer\/skills\/plan\/SKILL\.md\n.*\n {6}1: # Plan é\n.*\n {6}1: ours\n$/,
  );
  assert.equal(text(folder, ".sonometer/skills/plan/SKILL.md"), "ours\n");
});

test("skills that can't be read stop it before it writes", (t) => {
  const folder = named(t, "a");
  const { exitCode, stdout, stderr } = sonometer(folder, ["init"], withSkills(t, { skills: "" }));
  assert.deepEqual([exitCode, stdout], [2, ""]);
  assert.match(
    stderr,
    /^Sonometer can't read its own skills, so nothing was written: ENOTDIR.*\. Install Sonometer again\.\n$/,
  );
  assert.deepEqual(readdirSync(folder), []);
});

test("a package that has lost its skills stops it before it writes", (t) => {
  const empty = withSkills(t, {});
  mkdirSync(join(empty, "skills"));
  const packages: [string, RegExp][] = [
    [withSkills(t, {}), /ENOENT/],
    [empty, /the folder is empty/],
  ];
  for (const [from, why] of packages) {
    const folder = named(t, "a");
    const { exitCode, stdout, stderr } = sonometer(folder, ["init"], from);
    assert.deepEqual([exitCode, stdout], [2, ""]);
    assert.match(stderr, /^Sonometer can't read its own skills, so nothing was written: /);
    assert.match(stderr, why);
    assert.deepEqual(readdirSync(folder), []);
  }
});

test("a skill that leads nowhere stops it before it writes", (t) => {
  const folder = named(t, "a");
  const from = withSkills(t, { "skills/plan/SKILL.md": "# Plan\n" });
  symlinkSync(join(from, "nowhere"), join(from, "skills/plan/a\u001b.md"));
  const { exitCode, stdout, stderr } = sonometer(folder, ["init"], from);
  assert.deepEqual([exitCode, stdout], [2, ""]);
  assert.match(
    stderr,
    /^Sonometer can't read its own skills, so nothing was written: ENOENT.*a\\u\{1b\}\.md'\. Install Sonometer again\.\n$/,
  );
  assert.ok(!stderr.includes("\u001b"));
  assert.deepEqual(readdirSync(folder), []);
});

test("an odd character in a skill's file name can't garble the terminal", (t) => {
  const folder = named(t, "a");
  const from = withSkills(t, { "skills/a\u001b.md": "ours\n" });
  const first = sonometer(folder, ["init"], from).stdout;
  assert.match(first, /\n {2}\.sonometer\/skills\/a\\u\{1b\}\.md\n/);
  write(folder, { ".sonometer/skills/a\u001b.md": "yours\n" });
  const second = sonometer(folder, ["init"], from).stdout;
  assert.match(second, /\n {2}\.sonometer\/skills\/a\\u\{1b\}\.md\n {4}Only in what/);
  assert.ok(!(first + second).includes("\u001b"));
});
