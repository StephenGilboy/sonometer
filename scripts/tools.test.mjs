import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { delimiter, join } from "node:path";
import { test } from "node:test";
import { copyRepository, REPOSITORY, temporaryFolder } from "./copy.mjs";
import { findTools, readPins, toolProblems } from "./tools.mjs";

const pins = { node: "26.0.1", pnpm: "12.0.2", rust: "1.0.3", bindgen: "0.2.4" };
/** @type {import("./tools.mjs").Found} */
const right = { ...pins, missingRustParts: [], clone: "full" };

test("the pinned tools in a full clone give no problem", () => {
  assert.deepEqual(toolProblems(pins, right), []);
});

/** @type {[string, Partial<import("./tools.mjs").Found>, string, RegExp][]} */
const wrongTools = [
  [
    "Node",
    { node: "24.1.0" },
    "You have Node 24.1.0. This project needs 26.0.1.",
    /nodejs\.org.*26\.0\.1/,
  ],
  ["pnpm", { pnpm: "11.0.0" }, "You have pnpm 11.0.0. This project needs 12.0.2.", /pnpm@12\.0\.2/],
  [
    "Rust",
    { rust: "1.99.0" },
    "You have Rust 1.99.0. This project needs 1.0.3.",
    /rustup toolchain install 1\.0\.3 /,
  ],
  [
    "wasm-bindgen",
    { bindgen: "0.2.9" },
    "You have wasm-bindgen 0.2.9. This project needs 0.2.4.",
    /wasm-bindgen-cli --version 0\.2\.4/,
  ],
  [
    "a missing pnpm",
    { pnpm: undefined },
    "You don't have pnpm. This project needs 12.0.2.",
    /pnpm@12\.0\.2/,
  ],
];
for (const [name, change, sentence, howToGet] of wrongTools) {
  test(`${name} at another version is one problem that says how to get the right one`, () => {
    const problems = toolProblems(pins, { ...right, ...change });
    assert.equal(problems.length, 1);
    const [first, second] = String(problems[0]).split("\n");
    assert.equal(first, sentence);
    assert.match(String(second), howToGet);
  });
}

test("a missing part of the right Rust is named", () => {
  const problems = toolProblems(pins, { ...right, missingRustParts: ["clippy"] });
  assert.equal(problems.length, 1);
  assert.match(
    String(problems[0]),
    /^Rust 1\.0\.3 is here without clippy\.\n.*rustup component add/,
  );
});

test("a missing Rust is reported once and not part by part", () => {
  const found = { ...right, rust: undefined, missingRustParts: ["rustfmt", "clippy"] };
  assert.equal(toolProblems(pins, found).length, 1);
});

test("a pin that can't be read is a problem even when nothing was found to compare", () => {
  const problems = toolProblems({ ...pins, rust: undefined }, { ...right, rust: undefined });
  assert.deepEqual(problems, [
    "Could not read the version of Rust this project needs from rust-toolchain.toml.",
  ]);
});

test("a clone whose history can't be judged is a problem", () => {
  const problems = toolProblems(pins, { ...right, clone: "unknown" });
  assert.equal(problems.length, 1);
  assert.match(String(problems[0]), /^Could not tell whether this clone has the full history/);
});

test("every pin is read from its own file", (t) => {
  const root = temporaryFolder(t);
  /** @param {string} node @param {string} rust @param {string} bindgen */
  const write = (node, rust, bindgen) => {
    const devEngines = { runtime: { version: node }, packageManager: { version: "12.0.2" } };
    writeFileSync(join(root, "package.json"), JSON.stringify({ devEngines }));
    writeFileSync(join(root, "rust-toolchain.toml"), `[toolchain]\nchannel = "${rust}"\n`);
    writeFileSync(join(root, "Cargo.toml"), `[x]\nwasm-bindgen = "${bindgen}"\n`);
  };
  write("26.0.1", "1.0.3", "=0.2.4");
  assert.deepEqual(readPins(root), pins);
  write("^26.0.1", "stable", "0.2.4");
  assert.deepEqual(readPins(root), {
    node: undefined,
    pnpm: "12.0.2",
    rust: undefined,
    bindgen: undefined,
  });
});

test("pnpm leaves a wrong Node or pnpm for this project's own check to report", () => {
  const { devEngines } = JSON.parse(readFileSync(join(REPOSITORY, "package.json"), "utf8"));
  assert.equal(devEngines.runtime.onFail, "ignore");
  assert.equal(devEngines.packageManager.onFail, "ignore");
});

test("a shallow clone is told apart from a full one", (t) => {
  const folder = temporaryFolder(t);
  const origin = join(folder, "origin");
  mkdirSync(origin);
  /** @param {string} cwd @param {string[]} args */
  const git = (cwd, ...args) =>
    execFileSync(
      "git",
      [
        "-c",
        "user.name=A",
        "-c",
        "user.email=a@example.com",
        "-c",
        "commit.gpgsign=false",
        ...args,
      ],
      {
        cwd,
        stdio: "pipe",
      },
    );
  git(origin, "init");
  git(origin, "commit", "--allow-empty", "-m", "one");
  git(origin, "commit", "--allow-empty", "-m", "two");
  git(folder, "clone", `file://${origin}`, "full");
  git(folder, "clone", "--depth", "1", `file://${origin}`, "shallow");

  assert.equal(findTools(join(folder, "full"), process.env).clone, "full");
  const { clone } = findTools(join(folder, "shallow"), process.env);
  assert.equal(clone, "shallow");
  const problems = toolProblems(pins, { ...right, clone });
  assert.equal(problems.length, 1);
  assert.match(String(problems[0]), /^This clone is shallow.*\n.*git fetch --unshallow$/);
});

/**
 * Makes a folder of invented tools, and the environment that finds them first.
 * @param {string} bin
 * @param {Record<string, string>} tools name and shell script
 */
function inventTools(bin, tools) {
  mkdirSync(bin);
  for (const [name, script] of Object.entries(tools)) {
    writeFileSync(join(bin, name), `#!/bin/sh\n${script}\n`, { mode: 0o755 });
  }
  return { ...process.env, PATH: `${bin}${delimiter}${process.env.PATH}` };
}

test("asking for the tools names each missing part of Rust and tells rustup to download nothing", (t) => {
  const root = temporaryFolder(t);
  const env = inventTools(join(root, "bin"), {
    rustc: `if [ "$1" = --version ]; then echo "rustc auto-install=$RUSTUP_AUTO_INSTALL x"; else echo "${root}/nowhere"; fi`,
    cargo: '[ "$1" = fmt ]',
    pnpm: "echo 1.2.3",
    "wasm-bindgen": "exit 1",
  });
  assert.deepEqual(findTools(root, env), {
    node: process.versions.node,
    pnpm: "1.2.3",
    rust: "auto-install=0",
    bindgen: undefined,
    missingRustParts: ["clippy", "the wasm32-unknown-unknown target"],
    clone: "unknown",
  });
});

test("two wrong tools are both reported by `pnpm verify`, before anything is installed", (t) => {
  const root = copyRepository(t);
  const log = join(root, "asked.txt");
  const answer = (/** @type {string} */ text) => `echo "$0 $*" >> "${log}"\necho "${text}"`;
  const env = inventTools(join(root, "invented-tools"), {
    rustc: answer("rustc 1.2.3 (invented)"),
    cargo: answer("cargo 1.2.3"),
    "wasm-bindgen": answer("wasm-bindgen 9.9.9"),
  });
  const result = spawnSync("pnpm", ["verify"], { cwd: root, encoding: "utf8", env });

  assert.notEqual(result.status, 0);
  assert.match(result.stderr, /You have Rust 1\.2\.3\. This project needs /);
  assert.match(result.stderr, /You have wasm-bindgen 9\.9\.9\. This project needs /);
  assert.match(result.stderr, /stopped at step 1 of 6/);
  assert.equal(existsSync(join(root, "node_modules")), false);
  const asked = readFileSync(log, "utf8").trim().split("\n");
  assert.deepEqual(
    asked.filter((line) => !/--version$|--print target-libdir/.test(line)),
    [],
  );
});
