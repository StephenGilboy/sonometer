// What `sonometer init` writes, held against the reader and the check.
import assert from "node:assert/strict";
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { type TestContext, test } from "node:test";
import { addition, check, differences, setup } from "../src/core.ts";
import { readRepository } from "../src/reader.ts";
import { readToml } from "../src/toml.ts";
import type { Setup } from "../types/answers.d.ts";
import { EXCEPTIONS, FIELDS, REQUIREMENTS, repository, SONOMETER } from "./fixtures.ts";
import { type Files, temporaryFolder, write } from "./repository.ts";

const setupFor = (folder_name: string) => setup({ folder_name, sonometer: "missing" });

const files = ({ files }: Setup): Files =>
  Object.fromEntries(files.map(({ path, text }) => [path, text]));

/** The text with the example in its last paragraph in use, and nothing else. */
function inUse(text: string | undefined): string {
  const paragraphs = (text ?? "").split("\n\n");
  const example = paragraphs.pop() ?? "";
  assert.match(example, /^(# .+\n)+$/);
  return [...paragraphs, example.replaceAll(/^# /gm, "")].join("\n\n");
}

function answer(t: TestContext, setup: Setup, more: Files = {}) {
  const folder = temporaryFolder(t);
  write(folder, { ...files(setup), ...more });
  for (const path of setup.folders) mkdirSync(join(folder, path));
  return check(readRepository(folder));
}

test("the setup passes its own check, whatever the folder is called", (t) => {
  for (const name of ["Harbour Desk", 'a "b" \\c', "a\nb\u007f\u0001", "日本", "{slug}", " ", ""]) {
    const it = setupFor(name);
    const { findings, evals, exit_code, requirements_not_tested } = answer(t, it);
    assert.deepEqual([findings, evals, exit_code, requirements_not_tested], [[], [], 0, []], name);
    const toml = readToml(it.files[0]?.text ?? "");
    const table = "json" in toml ? JSON.parse(toml.json) : undefined;
    assert.deepEqual(Object.keys(table), ["format", "slug", "name"]);
    assert.equal(table.name, name.trim() === "" ? "repository" : name);
  }
});

test("the examples of a price and a requirement are sound once they are in use", (t) => {
  const it = setupFor("a");
  const { findings, requirements_not_tested } = answer(t, it, {
    [SONOMETER]: inUse(files(it)[SONOMETER]?.toString()),
    [REQUIREMENTS]: inUse(files(it)[REQUIREMENTS]?.toString()),
  });
  assert.deepEqual(findings, []);
  assert.deepEqual(requirements_not_tested, ["R1"]);
});

test("the example of a price is one that the check uses", (t) => {
  const text = inUse(files(setupFor("a"))[SONOMETER]?.toString());
  const folder = repository(t, { write: { [SONOMETER]: text } });
  assert.equal(check(readRepository(folder)).evals[0]?.estimated_cost, 0.03168);
});

test("the example of an exception waits for the Owner, and then counts", (t) => {
  const text = inUse(files(setupFor("a"))[EXCEPTIONS]?.toString());
  const answered = (more: string) =>
    check(readRepository(repository(t, { write: { [EXCEPTIONS]: text + more } })));
  const waiting = answered("");
  const problems = waiting.findings.filter(({ state }) => state === "problem");
  assert.deepEqual(
    problems.map(({ field, sentence }) => [field, sentence]),
    [["exception.1.approved_by", "This exception is awaiting approval, so it changes nothing."]],
  );
  assert.deepEqual(waiting.exceptions, []);
  const approved = answered('approved_by = "Ada"\n');
  assert.equal(approved.exit_code, 0);
  assert.equal(approved.exceptions.length, 1);
});

test("the setup reaches TypeScript under the names the Rust types give it", () => {
  const { folders, files, lines, note } = setup({
    folder_name: "a",
    sonometer: { json: '{ "results": "out/evals" }' },
  });
  assert.deepEqual(folders, [".sonometer/projects", ".sonometer/adapters"]);
  assert.deepEqual(
    files.map(({ path, text }) => [path, text.includes('name = "a"')]),
    [
      [SONOMETER, true],
      [REQUIREMENTS, false],
      [EXCEPTIONS, false],
      [FIELDS, false],
    ],
  );
  assert.deepEqual(
    lines.map(({ path, line }) => [path, line]),
    [
      [".gitignore", "out/evals/"],
      ["AGENTS.md", "Before measuring how a model behaves, read .sonometer/skills/."],
    ],
  );
  assert.equal(note, null);
  const unread = setup({ folder_name: "a", sonometer: { not_toml: { line: 1 } } });
  assert.match(unread.note ?? "", /^The results folder could not be read/);
});

test("two texts and a line reach the core each in its own place", () => {
  const { only_there, only_wanted } = differences({ there: "a\nx\n", wanted: "a\n\ny\n" });
  const pairs = (lines: typeof only_there) => lines.map(({ number, text }) => [number, text]);
  assert.deepEqual(
    [pairs(only_there), pairs(only_wanted)],
    [
      [[2, "x"]],
      [
        [2, ""],
        [3, "y"],
      ],
    ],
  );
  assert.equal(addition({ there: "a", line: "b" }), "\nb\n");
  assert.equal(addition({ there: "b", line: "b" }), null);
});
