import assert from "node:assert/strict";
import {
  cpSync,
  existsSync,
  mkdirSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { dirname, join } from "node:path";
import { after, before, describe, test } from "node:test";
import { copyRepository, REPOSITORY, temporaryFolder } from "./copy.mjs";
import { runSteps, STEPS } from "./verify.mjs";

const CORE = "crates/sonometer-core/src/lib.rs";

/**
 * Runs steps and keeps what they print. A `node --test` that sees
 * NODE_TEST_CONTEXT skips every file and passes, so it must not see it.
 * @param {import("./verify.mjs").Step[]} steps
 * @param {string} root
 */
function run(steps, root) {
  const { NODE_TEST_CONTEXT: _, ...env } = process.env;
  /** @type {string[]} */
  const said = [];
  const passed = runSteps(steps, { root, env, stdio: "pipe" }, (line) => said.push(line));
  return { passed, output: said.join("\n") };
}

/** @param {string} name */
function step(name) {
  const found = STEPS.find((candidate) => candidate.name === name);
  assert.ok(found, `there is no step named ${name}`);
  return found;
}

test("the steps run in the order the story gives", () => {
  assert.deepEqual(
    STEPS.map(({ name }) => name),
    ["tools", "install", "formatting and lints", "build", "types", "tests"],
  );
});

test("a failing step is named and stops the ones after it", () => {
  /** @type {string[]} */
  const ran = [];
  /** @param {string} name @param {string} [problem] */
  const invented = (name, problem) => ({
    name,
    actions: [
      () => {
        ran.push(name);
        return problem;
      },
    ],
  });
  const steps = [invented("first"), invented("second", "It broke."), invented("third")];
  const { passed, output } = run(steps, REPOSITORY);
  assert.equal(passed, false);
  assert.deepEqual(ran, ["first", "second"]);
  assert.match(output, /It broke\.\n\n.*stopped at step 2 of 3: second/);
});

test("steps that all succeed pass", () => {
  const { passed, output } = run([{ name: "only", actions: [() => undefined] }], REPOSITORY);
  assert.equal(passed, true);
  assert.doesNotMatch(output, /stopped/);
});

describe("in a copy of the repository", () => {
  /** @type {string} */
  let root;
  /** @type {(() => void)[]} */
  const cleanups = [];
  after(() => {
    for (const clean of cleanups) clean();
  });

  before(() => {
    root = copyRepository({ after: (clean) => cleanups.push(clean) });
    symlinkSync(join(REPOSITORY, "node_modules"), join(root, "node_modules"));
    for (const built of ["dist", "wasm"]) {
      const folder = join("packages/sonometer", built);
      cpSync(join(REPOSITORY, folder), join(root, folder), { recursive: true });
    }
  });

  /**
   * Changes one file for the length of `check`, then puts it back.
   * @param {string} file
   * @param {(text: string) => string} change
   * @param {() => void} check
   */
  const withChange = (file, change, check) => {
    const path = join(root, file);
    const old = existsSync(path) ? readFileSync(path, "utf8") : undefined;
    const changed = change(old ?? "");
    assert.notEqual(changed, old, "the fault changed nothing");
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, changed);
    try {
      check();
    } finally {
      if (old === undefined) rmSync(path);
      else writeFileSync(path, old);
    }
  };
  /** @param {string} text */
  const add = (text) => (/** @type {string} */ old) => old + text;

  test("the untouched copy passes the lints, the types and the tests", () => {
    const proofs = ["packages/sonometer/test/proof.test.ts", "scripts/proof.test.mjs"];
    /** @param {string} file */
    const writesMarker = (file) =>
      add(`import { writeFileSync } from "node:fs";\nwriteFileSync("${file}.ran", "");\n`);
    withChange(String(proofs[0]), writesMarker(String(proofs[0])), () => {
      withChange(String(proofs[1]), writesMarker(String(proofs[1])), () => {
        const { passed, output } = run(["types", "tests"].map(step), root);
        assert.equal(passed, true, output);
      });
    });
    for (const file of proofs) {
      assert.ok(existsSync(join(root, `${file}.ran`)), `${file} did not run`);
    }
    const lints = run([step("formatting and lints")], root);
    assert.equal(lints.passed, true, lints.output);
  });

  /** @type {[fault: string, step: string, file: string, change: (text: string) => string, says: RegExp][]} */
  const faults = [
    [
      "a failing Rust test",
      "tests",
      CORE,
      add(
        "\n#[cfg(test)]\nmod fault {\n    #[test]\n    fn fails() {\n        assert_eq!(1, 2);\n    }\n}\n",
      ),
      /fault::fails/,
    ],
    [
      "a failing TypeScript test",
      "tests",
      "packages/sonometer/test/fault.test.ts",
      add(
        'import { test } from "node:test";\n\ntest("invented fault", () => {\n  throw new Error();\n});\n',
      ),
      /invented fault/,
    ],
    [
      "a type error in the source",
      "types",
      "packages/sonometer/src/fault.ts",
      add('export const fault: number = "text";\n'),
      /src\/fault\.ts.*TS2322/,
    ],
    [
      "a type error in a test",
      "types",
      "packages/sonometer/test/fault.ts",
      add('export const fault: number = "text";\n'),
      /test\/fault\.ts.*TS2322/,
    ],
    [
      "a type error in a script",
      "types",
      "scripts/fault.mjs",
      add('/** @type {number} */\nexport const fault = "text";\n'),
      /fault\.mjs.*TS2322/,
    ],
    ["badly formatted Rust", "formatting and lints", CORE, add("\nfn  fault( ) { }\n"), /Diff in/],
    [
      "badly formatted TypeScript",
      "formatting and lints",
      "packages/sonometer/src/fault.ts",
      add("export const fault  =  1\n"),
      /fault\.ts/,
    ],
    [
      "a lint in TypeScript",
      "formatting and lints",
      "packages/sonometer/src/fault.ts",
      add("export const fault = (value: any) => value;\n"),
      /noExplicitAny/,
    ],
    [
      "a warning in TypeScript",
      "formatting and lints",
      "packages/sonometer/src/fault.ts",
      add("const fault = 1;\nexport const other = 2;\n"),
      /noUnusedVariables/,
    ],
    [
      "a warning in a Rust test",
      "formatting and lints",
      CORE,
      add(
        "\n#[cfg(test)]\nmod fault {\n    #[test]\n    fn warns() {\n        let unused = 1;\n    }\n}\n",
      ),
      /unused variable/,
    ],
    [
      "unwrap() outside a test",
      "formatting and lints",
      CORE,
      add("\npub fn fault(value: Option<u32>) -> u32 {\n    value.unwrap()\n}\n"),
      /used `unwrap\(\)`/,
    ],
    [
      "expect() outside a test",
      "formatting and lints",
      CORE,
      add('\npub fn fault(value: Option<u32>) -> u32 {\n    value.expect("a value")\n}\n'),
      /used `expect\(\)`/,
    ],
    [
      "panic! outside a test",
      "formatting and lints",
      CORE,
      add('\npub fn fault() {\n    panic!("no")\n}\n'),
      /`panic` should not be present/,
    ],
    [
      "an unsafe block",
      "formatting and lints",
      CORE,
      add("\npub fn fault(value: *const u32) -> u32 {\n    unsafe { *value }\n}\n"),
      /usage of an `unsafe` block/,
    ],
  ];
  for (const [fault, name, file, change, says] of faults) {
    test(`${fault} stops the step "${name}"`, () => {
      withChange(file, change, () => {
        const { passed, output } = run([step(name)], root);
        assert.equal(passed, false);
        assert.match(output, says);
      });
    });
  }

  test("unwrap(), expect() and panic! inside a test pass the lints", () => {
    const inside = add(`
#[cfg(test)]
mod more {
    #[test]
    fn unwraps() {
        let two: u32 = "2".parse().unwrap();
        let three: u32 = "3".parse().expect("a number");
        if two == three {
            panic!("two is not three");
        }
    }
}
`);
    withChange(CORE, inside, () => {
      const { passed, output } = run([step("formatting and lints")], root);
      assert.equal(passed, true, output);
    });
  });
});

test("the build starts by removing what the last one made", (t) => {
  const root = temporaryFolder(t);
  const folders = ["dist", "wasm"].map((name) => join(root, "packages/sonometer", name));
  for (const folder of folders) {
    mkdirSync(folder, { recursive: true });
    writeFileSync(join(folder, "old.js"), "");
  }
  run([{ name: "build", actions: step("build").actions.slice(0, 1) }], root);
  assert.deepEqual(folders.filter(existsSync), []);
});

test("each lockfile that doesn't match its manifest stops the install", (t) => {
  const root = copyRepository(t);
  const actions = step("install").actions;
  assert.equal(actions.length, 2);
  /** @type {[string, string, string, RegExp][]} */
  const manifests = [
    ["package.json", '"@types/node": "', '"@types/node": "1', /ERR_PNPM_OUTDATED_LOCKFILE/],
    ["Cargo.toml", 'version = "0.0.0"', 'version = "0.0.1"', /lock file .*--locked/s],
  ];
  manifests.forEach(([file, from, to, says], index) => {
    const path = join(root, file);
    writeFileSync(path, readFileSync(path, "utf8").replace(from, to));
    const { passed, output } = run(
      [{ name: "one", actions: actions.slice(index, index + 1) }],
      root,
    );
    assert.equal(passed, false);
    assert.match(output, says);
  });
});

test("a repository with no TypeScript tests is a failure and not a pass", (t) => {
  const root = temporaryFolder(t);
  mkdirSync(join(root, "packages"));
  mkdirSync(join(root, "scripts"));
  const last = step("tests").actions.slice(-1);
  const { passed, output } = run([{ name: "tests", actions: last }], root);
  assert.equal(passed, false);
  assert.match(output, /found no TypeScript tests/);
});
