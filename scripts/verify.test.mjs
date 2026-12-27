import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
  cpSync,
  existsSync,
  mkdirSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { after, before, describe, test } from "node:test";
import { copyRepository, REPOSITORY, temporaryFolder } from "./copy.mjs";
import { command, runSteps, STEPS } from "./verify.mjs";

const CORE = "crates/sonometer-core/src/lib.rs";

/**
 * Runs steps and keeps what they print. This process has NODE_TEST_CONTEXT
 * set, so these tests also show that the test step works in spite of it.
 * @param {import("./verify.mjs").Step[]} steps
 * @param {string} root
 */
function run(steps, root, env = process.env) {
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

test("a command that is killed fails its step and is said to be killed", () => {
  const killed = { name: "only", actions: [command("sh", "-c", "kill -9 $$")] };
  const { passed, output } = run([killed], REPOSITORY);
  assert.equal(passed, false);
  assert.match(output, /This failed: sh .*\(killed by SIGKILL\)/);
});

/**
 * Lets a copy of the repository use what is installed in this one.
 * @param {string} copy
 */
function linkInstalled(copy) {
  for (const folder of ["node_modules", "packages/sonometer/node_modules"]) {
    symlinkSync(join(REPOSITORY, folder), join(copy, folder));
  }
}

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
    linkInstalled(root);
    for (const built of ["dist", "types", "wasm"]) {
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
    const proofs = [
      "packages/sonometer/test/proof.test.ts",
      "packages/sonometer/test/wasm/deep/proof.test.mts",
      "packages/sonometer/src/proof.test.ts",
      "scripts/deep/proof.test.mjs",
    ];
    /** @param {string} file */
    const writesMarker = (file) =>
      add(`import { writeFileSync } from "node:fs";\nwriteFileSync("${file}.ran", "");\n`);
    const runAll = () => {
      const { passed, output } = run(["types", "tests"].map(step), root);
      assert.equal(passed, true, output);
    };
    proofs.reduceRight(
      (check, file) => () => withChange(file, writesMarker(file), check),
      runAll,
    )();
    for (const file of proofs) {
      assert.ok(existsSync(join(root, `${file}.ran`)), `${file} did not run`);
    }
    const lints = run([step("formatting and lints")], root);
    assert.equal(lints.passed, true, lints.output);
  });

  /**
   * @param {string} file
   * @returns {[string, string, string, (text: string) => string, RegExp]}
   */
  const wouldNotRun = (file) => [
    `a test that would never run, ${file},`,
    "tests",
    file,
    add("export {};\n"),
    new RegExp(`would never run.*\\n${file.replace(/[[\](){}.]/g, "\\$&")}\\n`, "s"),
  ];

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
    ...[
      "src/fault.spec.ts",
      "test/fault.tests.ts",
      "test/fault-test.ts",
      "test/fault_test.ts",
      "test/fault.specs.ts",
      "test/Fault.Test.ts",
      "test/fault.test.tsx",
      "test/test.ts",
      "test/[id]/fault.test.ts",
      "test/{a,b}/fault.test.ts",
      "test/(a)/fault.test.ts",
    ].map((file) => wouldNotRun(`packages/sonometer/${file}`)),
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
    ...["fault.test.ts", "test/deep/fault.test.mjs"].map(
      /** @returns {[string, string, string, (text: string) => string, RegExp]} */
      (file) => [
        `a type error in ${file}`,
        "types",
        `packages/sonometer/${file}`,
        add('import { join } from "node:path";\n\njoin(1);\n'),
        /fault\.test\.m?[jt]s.*TS2345/,
      ],
    ),
    [
      "a type error in a script",
      "types",
      "scripts/fault.mjs",
      add('/** @type {number} */\nexport const fault = "text";\n'),
      /fault\.mjs.*TS2322/,
    ],
    [
      "a type error in a nested script",
      "types",
      "scripts/deep/fault.ts",
      add('export const fault: number = "text";\n'),
      /deep\/fault\.ts.*TS2322/,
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

  const refuse = { name: "tests", actions: step("tests").actions.slice(0, 1) };

  test("a file that uses node:test is refused, whatever its name", () => {
    const uses = [
      'import { test } from "node:test";\n',
      "import {\n  test,\n} from 'node:test';\n",
      'import "node:test";\n',
      'const { test } = await import("node:test");\n',
      'const { test } = require("node:test");\n',
    ];
    for (const file of ["packages/sonometer/test/fault.ts", "scripts/deep/faultTest.mjs"]) {
      for (const text of uses) {
        withChange(file, add(text), () => {
          const { passed, output } = run([refuse], root);
          assert.equal(passed, false, text);
          assert.match(output, new RegExp(`would never run:\n${file.replace(".", "\\.")}\n`));
        });
      }
    }
  });

  test("a file that only looks a little like a test is no reason to stop", () => {
    const files = {
      "src/latest.ts": "// This doesn't use node:test.\n",
      "src/contest.ts": "\n",
      "test/specs/names.ts": "// Nor this.\n",
      "test/a.md": 'import "node:test";\n',
    };
    for (const [file, text] of Object.entries(files)) {
      withChange(`packages/sonometer/${file}`, add(text), () => {
        const { passed, output } = run([refuse], root);
        assert.equal(passed, true, output);
      });
    }
  });

  test("a failing Rust test is noticed when cargo is told to run something else", () => {
    const rustTests = { name: "tests", actions: step("tests").actions.slice(1, 2) };
    const host = /^host: (.*)$/m.exec(
      spawnSync("rustc", ["-vV"], { encoding: "utf8" }).stdout,
    )?.[1];
    assert.ok(host);
    const runner = `CARGO_TARGET_${host.toUpperCase().replaceAll("-", "_")}_RUNNER`;
    const fault = add(
      "\n#[cfg(test)]\nmod fault {\n    #[test]\n    fn fails() {\n        assert_eq!(1, 2);\n    }\n}\n",
    );
    withChange(CORE, fault, () => {
      const { passed, output } = run([rustTests], root, { ...process.env, [runner]: "true" });
      assert.equal(passed, false);
      assert.match(output, /fault::fails/);
    });
  });

  test("a failing TypeScript test is noticed when NODE_OPTIONS asks for fewer tests", () => {
    const typeScriptTests = { name: "tests", actions: step("tests").actions.slice(-1) };
    const fault = add(
      'import { test } from "node:test";\n\ntest("invented fault", () => {\n  throw new Error();\n});\n',
    );
    withChange("packages/sonometer/test/fault.test.ts", fault, () => {
      for (const option of ["--test-only", "--test-name-pattern=nothing"]) {
        const { passed } = run([typeScriptTests], root, { ...process.env, NODE_OPTIONS: option });
        assert.equal(passed, false, option);
      }
    });
  });

  test("a lint is noticed when the environment tells Rust to allow everything", () => {
    const fault = add("\npub fn fault(value: Option<u32>) -> u32 {\n    value.unwrap()\n}\n");
    withChange(CORE, fault, () => {
      for (const name of ["RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "CARGO_BUILD_RUSTFLAGS"]) {
        const env = { ...process.env, [name]: "--cap-lints=allow" };
        const { passed, output } = run([step("formatting and lints")], root, env);
        assert.equal(passed, false, name);
        assert.match(output, /used `unwrap\(\)`/);
      }
    });
  });

  test("unwrap() in code that only WebAssembly builds stops the lints", () => {
    const fault = add(
      '\n#[cfg(target_arch = "wasm32")]\npub fn fault(value: Option<u32>) -> u32 {\n    value.unwrap()\n}\n',
    );
    for (const file of [CORE, "crates/sonometer-wasm/src/lib.rs"]) {
      withChange(file, fault, () => {
        const { passed, output } = run([step("formatting and lints")], root);
        assert.equal(passed, false, file);
        assert.match(output, /used `unwrap\(\)`/);
      });
    }
  });

  test("unwrap() in code that only the packaged build has stops the lints", () => {
    const fault = add(
      '\n#[cfg(all(target_arch = "wasm32", not(debug_assertions)))]\npub fn fault(value: Option<u32>) -> u32 {\n    value.unwrap()\n}\n',
    );
    withChange(CORE, fault, () => {
      const { passed, output } = run([step("formatting and lints")], root);
      assert.equal(passed, false);
      assert.match(output, /used `unwrap\(\)`/);
    });
  });

  test('an unsafe block in the binding stops the step "formatting and lints"', () => {
    const fault = add("\npub fn fault(value: *const u32) -> u32 {\n    unsafe { *value }\n}\n");
    withChange("crates/sonometer-wasm/src/lib.rs", fault, () => {
      const { passed, output } = run([step("formatting and lints")], root);
      assert.equal(passed, false);
      assert.match(output, /usage of an `unsafe` block/);
    });
  });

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
  const folders = ["dist", "types", "wasm"].map((name) => join(root, "packages/sonometer", name));
  for (const folder of folders) {
    mkdirSync(folder, { recursive: true });
    writeFileSync(join(folder, "old.js"), "");
  }
  run([{ name: "build", actions: step("build").actions.slice(0, 1) }], root);
  assert.deepEqual(folders.filter(existsSync), []);
});

test('the build packages the core as it is now, and a field renamed in Rust stops the step "types"', (t) => {
  const root = copyRepository(t);
  linkInstalled(root);
  const core = join(root, CORE);
  const text = readFileSync(core, "utf8");
  writeFileSync(core, text.replace(/(DEFINITION_FORMAT: u32) = \d+/, "$1 = 77"));
  const plan = join(root, "crates/sonometer-core/src/plan/mod.rs");
  const field = "    pub cases_interval: Interval,";
  const answers = readFileSync(plan, "utf8");
  assert.ok(answers.includes(field), "the field to rename is gone");
  writeFileSync(plan, answers.replace(field, `    #[serde(rename = "renamed")]\n${field}`));
  writeFileSync(join(root, "packages/sonometer/src/left-out.test.ts"), "");
  // Cargo is also told to put its output somewhere else, and given other flags.
  const env = {
    ...process.env,
    CARGO_TARGET_DIR: join(root, "elsewhere"),
    RUSTFLAGS: "--cap-lints=allow",
    CARGO_ENCODED_RUSTFLAGS: "--cap-lints=allow",
  };
  const { passed, output } = run([step("build")], root, env);
  assert.equal(passed, true, output);
  const dist = join(root, "packages/sonometer/dist");
  const version = spawnSync(process.execPath, [join(dist, "cli.js"), "--version"], {
    encoding: "utf8",
  });
  assert.match(version.stdout, /definition format 77/);
  assert.equal(existsSync(join(dist, "left-out.test.js")), false, "a test was packaged");
  const wasm = readFileSync(join(root, "packages/sonometer/wasm/sonometer_wasm_bg.wasm"), "latin1");
  assert.ok(wasm.includes("/cargo/registry/"), "no path was replaced");
  const { stdout } = spawnSync("rustc", ["--print", "sysroot"], { encoding: "utf8" });
  const cargo = process.env.CARGO_HOME ?? join(homedir(), ".cargo");
  for (const path of [cargo, root, stdout.trim(), homedir()]) {
    assert.ok(!wasm.includes(path), `the WebAssembly names ${path}`);
  }
  const types = run([step("types")], root, env);
  assert.equal(types.passed, false);
  assert.match(types.output, /'cases_interval' does not exist/);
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
  for (const folder of [
    "node_modules/a",
    "target/a",
    "packages/a/dist",
    "packages/a/types",
    "packages/a/wasm",
  ]) {
    mkdirSync(join(root, folder), { recursive: true });
    writeFileSync(join(root, folder, "not-ours.test.js"), "");
  }
  const last = step("tests").actions.slice(-1);
  const { passed, output } = run([{ name: "tests", actions: last }], root);
  assert.equal(passed, false);
  assert.match(output, /found no TypeScript tests/);
});
