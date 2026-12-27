import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { appendFileSync, cpSync, mkdtempSync, readFileSync, rmSync, symlinkSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { definitionFormat } from "../src/core.ts";
import { temporaryFolder, write } from "./repository.ts";
import { assertPlain } from "./terms.ts";

const PACKAGE = join(import.meta.dirname, "..");
const { version } = JSON.parse(readFileSync(join(PACKAGE, "package.json"), "utf8"));

/** Runs the built command, as someone who installed the package would. */
function sonometer(args: string[], folder = PACKAGE) {
  const result = spawnSync(process.execPath, [join(folder, "dist/cli.js"), ...args], {
    encoding: "utf8",
  });
  return { exitCode: result.status, stdout: result.stdout, stderr: result.stderr };
}

const LIST = /^Usage: sonometer <command>\n.*--help .*--version /s;

test("--version prints the package's version and the core's definition format", () => {
  assert.equal(definitionFormat(), 1);
  assert.deepEqual(sonometer(["--version"]), {
    exitCode: 0,
    stdout: `sonometer ${version} (definition format 1)\n`,
    stderr: "",
  });
});

test("--version prints whatever format the core returns", (t) => {
  const folder = mkdtempSync(join(tmpdir(), "sonometer-"));
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  cpSync(join(PACKAGE, "package.json"), join(folder, "package.json"));
  for (const built of ["dist", "wasm"]) {
    cpSync(join(PACKAGE, built), join(folder, built), { recursive: true });
  }
  symlinkSync(join(PACKAGE, "node_modules"), join(folder, "node_modules"));
  appendFileSync(
    join(folder, "wasm/sonometer_wasm.js"),
    '\nexports.definition_format = () => "7";\n',
  );
  assert.equal(
    sonometer(["--version"], folder).stdout,
    `sonometer ${version} (definition format 7)\n`,
  );
});

test("--help prints the commands to standard output and succeeds", () => {
  const { exitCode, stdout, stderr } = sonometer(["--help"]);
  assert.equal(exitCode, 0);
  assert.match(stdout, LIST);
  assertPlain(stdout);
  for (const command of ["plan", "list"])
    assert.match(stdout, new RegExp(`^  ${command} +\\S`, "m"));
  assert.equal(stderr, "");
});

test("no command prints the commands to standard error and exits 2", () => {
  const { exitCode, stdout, stderr } = sonometer([]);
  assert.equal(exitCode, 2);
  assert.equal(stdout, "");
  assert.match(stderr, LIST);
});

for (const name of ["frob", "toString", "__proto__", "version", ""]) {
  test(`the unknown command "${name}" is named before the commands that exist, and exits 2`, () => {
    const { exitCode, stdout, stderr } = sonometer([name, "--help"]);
    assert.equal(exitCode, 2);
    assert.equal(stdout, "");
    const [first, blank, ...list] = stderr.split("\n");
    assert.equal(first, `There is no command "${name}".`);
    assert.equal(blank, "");
    assert.match(list.join("\n"), LIST);
  });
}

test("a command that would garble the terminal is shown in an escaped form", () => {
  const { stderr } = sonometer(["\u001b[2J\nplan"]);
  assert.equal(stderr.split("\n")[0], 'There is no command "\\u{1b}[2J\\u{a}plan".');
});

test("a Node without what Sonometer needs is named before any file is read", (t) => {
  // Without Temporal, the parser calls every file a mistake, also one with no date in it.
  const folder = temporaryFolder(t);
  write(folder, { ".sonometer/projects/the-chat.toml": "a = 1\n" });
  const without = "data:text/javascript,delete globalThis.Temporal";
  for (const args of [["--version"], ["list"], []]) {
    const result = spawnSync(
      process.execPath,
      ["--import", without, join(PACKAGE, "dist/cli.js"), ...args],
      { cwd: folder, encoding: "utf8" },
    );
    assert.equal(result.status, 2);
    assert.equal(result.stdout, "");
    assert.equal(
      result.stderr,
      `Sonometer needs Node 26 or newer, and this is Node ${process.versions.node}.\n`,
    );
    assertPlain(result.stderr);
  }
});
