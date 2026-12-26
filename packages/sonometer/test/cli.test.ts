import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { definitionFormat } from "../src/core.ts";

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
  cpSync(join(PACKAGE, "dist"), join(folder, "dist"), { recursive: true });
  mkdirSync(join(folder, "wasm"));
  writeFileSync(join(folder, "wasm/package.json"), '{ "type": "commonjs" }');
  writeFileSync(join(folder, "wasm/sonometer_wasm.js"), 'exports.definition_format = () => "7";');
  assert.equal(
    sonometer(["--version"], folder).stdout,
    `sonometer ${version} (definition format 7)\n`,
  );
});

test("--help prints the commands to standard output and succeeds", () => {
  const { exitCode, stdout, stderr } = sonometer(["--help"]);
  assert.equal(exitCode, 0);
  assert.match(stdout, LIST);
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
