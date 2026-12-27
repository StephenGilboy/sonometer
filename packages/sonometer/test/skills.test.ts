// The skills, as `sonometer init` writes them.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { after, type TestContext, test } from "node:test";
import { setup } from "../src/core.ts";
import type { CheckAnswer } from "../types/answers.d.ts";
import { FIELDS, repository } from "./fixtures.ts";
import { blocks, known, wrongNames } from "./names.ts";
import { type Files, temporaryFolder, write } from "./repository.ts";
import { replacedWords } from "./terms.ts";

const PACKAGE = join(import.meta.dirname, "..");
const SKILLS = ".sonometer/skills";

const cleanUp: (() => void)[] = [];
after(() => {
  for (const clean of cleanUp) clean();
});
const outside = { after: (clean: () => void) => cleanUp.push(clean) };

function sonometer(folder: string, ...args: string[]) {
  const command = [join(PACKAGE, "dist/cli.js"), ...args];
  const { status, stdout } = spawnSync(process.execPath, command, {
    cwd: folder,
    encoding: "utf8",
  });
  return { exitCode: status, stdout };
}

function newRepository(t: Parameters<typeof temporaryFolder>[0]): string {
  const folder = temporaryFolder(t);
  assert.equal(sonometer(folder, "init").exitCode, 0);
  return folder;
}

const folder = newRepository(outside);
const names = known(outside, folder);
const read = (path: string) => readFileSync(join(folder, path), "utf8");
const skills = readdirSync(join(PACKAGE, "skills"));
const skill = (name: string) => read(`${SKILLS}/${name}/SKILL.md`);

/** Each file that a skill shows whole: its path in a line of its own, then its text. */
const shownFiles = (markdown: string): Files =>
  Object.fromEntries(
    [...markdown.matchAll(/^`(\S+)`\n\n```\w+\n([\s\S]*?)^```$/gm)].map(([, path, text]) => [
      path,
      text ?? "",
    ]),
  );

/** One numbered step, by the words it starts with. */
function step(markdown: string, title: string): string {
  const steps = markdown.split(/^(?=\d+\. \*\*|## )/m);
  const found = steps.filter((it) => it.replace(/^\d+\. /, "").startsWith(`**${title}.**`));
  assert.equal(found.length, 1, title);
  return found[0] ?? "";
}

test("the package has the skills that the tests below read", () => {
  assert.deepEqual(skills.toSorted(), ["write-an-eval"]);
});

test("`init` writes every skill as the package has it, and a second run changes nothing", (t) => {
  const there = newRepository(t);
  for (const name of skills) {
    const bytes = readFileSync(join(PACKAGE, "skills", name, "SKILL.md"));
    assert.deepEqual(readFileSync(join(there, SKILLS, name, "SKILL.md")), bytes);
  }
  assert.deepEqual(sonometer(there, "init").stdout, `Nothing changed in ${there}.\n`);
});

test("every file of the skills is UTF-8 with no byte order mark", () => {
  const files = readdirSync(join(PACKAGE, "skills"), { recursive: true, withFileTypes: true });
  for (const file of files.filter((it) => !it.isDirectory())) {
    const bytes = readFileSync(join(file.parentPath, file.name));
    // It throws at what isn't UTF-8.
    const text = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(bytes);
    assert.ok(!text.startsWith("\ufeff"), file.name);
  }
});

/** What is wrong with the start of a skill, as YAML that any agent can read. */
function faultsOfFrontMatter(name: string, markdown: string): string[] {
  const match = /^---\nname: (.*)\ndescription: (.*)\n---\n\n# /.exec(markdown);
  if (match === null) return ["not a name and a description"];
  const [, title = "", description = ""] = match;
  return [
    ...(title === name ? [] : ["another name"]),
    ...(description.length > 0 && description.length <= 1024 ? [] : ["length"]),
    ...(/: | #|:$|^[^A-Za-z]|\s$/.test(description) ? ["not plain YAML"] : []),
  ];
}

test("each skill opens with its folder's name and a description that is plain YAML", () => {
  const start = (name: string, description: string) =>
    faultsOfFrontMatter("a", `---\nname: ${name}\ndescription: ${description}\n---\n\n# A\n`);
  assert.deepEqual(start("a", "Use it to a, b or c."), []);
  assert.deepEqual(start("b", "Use it."), ["another name"]);
  assert.deepEqual(start("a", ""), ["length"]);
  assert.deepEqual(start("a", "a".repeat(1025)), ["length"]);
  for (const text of ["Use it when: now", "Use #1 or #2", "[Use it]", "Use it:", "Use it "]) {
    assert.deepEqual(start("a", text), ["not plain YAML"], text);
  }
  assert.deepEqual(start("a", "Use it.\nlicense: MIT"), ["not a name and a description"]);
  for (const name of skills) assert.deepEqual(faultsOfFrontMatter(name, skill(name)), [], name);
});

test("a skill names only what exists, and no word that the glossary has replaced", () => {
  for (const name of skills) {
    assert.deepEqual(wrongNames(skill(name), names), [], name);
    assert.deepEqual(replacedWords(skill(name)), [], name);
    assert.deepEqual(wrongNames(`${skill(name)}\n\`sonometer run\`\n`, names), ["sonometer run"]);
    assert.deepEqual(replacedWords(`${skill(name)} An actor.`), ["actor"]);
  }
});

test("every block that the names test leaves alone is held by a test below", () => {
  // They are the files of the example, and that test takes each.
  const files = Object.values(shownFiles(skill("write-an-eval")));
  const left = skills.flatMap((name) =>
    blocks(skill(name)).filter(({ language }) => ["json", "ts"].includes(language)),
  );
  assert.equal(left.length, 2);
  for (const { text } of left) assert.ok(files.includes(text), text);
});

test("each skill leaves money and exceptions to the Owner", () => {
  for (const name of skills) {
    const text = skill(name);
    assert.ok(text.includes("Ask the Owner before you do anything that costs money."), name);
    assert.ok(text.includes("Only the Owner approves an exception."), name);
  }
});

test("the fields are where the skills send their reader, at the step that needs them", () => {
  const page = setup({ folder_name: "a", sonometer: "missing" }).files.at(-1);
  assert.deepEqual(page, { path: FIELDS, text: read(FIELDS) });
  assert.ok(step(skill("write-an-eval"), "Write the eval").includes(`Open \`${FIELDS}\` now.`));
  for (const name of skills) {
    // `fields.md` alone leads nowhere.
    const text = skill(name).replaceAll(FIELDS, "");
    assert.ok(!text.includes("fields.md"), name);
  }
});

function answer(folder: string): CheckAnswer {
  const { exitCode, stdout } = sonometer(folder, "check", "--json");
  const answer: CheckAnswer = JSON.parse(stdout);
  assert.equal(answer.exit_code, exitCode);
  return answer;
}

test("the example is the complete example, and passes in a new repository", (t: TestContext) => {
  const example = shownFiles(skill("write-an-eval"));
  const fixture = repository(t);
  const files = readdirSync(fixture, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => join(entry.parentPath, entry.name).slice(fixture.length + 1));
  assert.deepEqual(Object.keys(example).sort(), files.sort());
  for (const file of files) {
    assert.equal(example[file], readFileSync(join(fixture, file), "utf8"), file);
  }
  const there = newRepository(t);
  assert.deepEqual(answer(there).evals, []);
  write(there, example);
  const { exit_code, evals, findings } = answer(there);
  assert.deepEqual([exit_code, evals.map(({ id }) => id)], [0, ["the-chat/planted-text"]]);
  assert.ok(findings.every(({ state }) => state !== "problem"));
});

test("the example says that it is invented, and what is only added to", () => {
  const [, example = ""] = skill("write-an-eval").split("\n## The example\n");
  assert.ok(example.startsWith("\nEverything in it is invented."));
  const kept = "add to `.sonometer/requirements.toml` and `.sonometer/sonometer.toml`, and never";
  assert.ok(example.includes(kept));
  assert.ok(example.includes("read on the provider's own page"));
});
