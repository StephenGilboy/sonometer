// `pnpm verify`: one command that says whether everything works. This file must
// start on an old Node, so that its first step can say Node is old.
import { spawnSync } from "node:child_process";
import { readdirSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { findTools, readPins, toolProblems } from "./tools.mjs";

/**
 * An action returns what went wrong, or undefined when nothing did.
 * @typedef {{ root: string, env: NodeJS.ProcessEnv, stdio: "inherit" | "pipe" }} Context
 * @typedef {(context: Context) => string | undefined} Action
 * @typedef {{ name: string, actions: Action[] }} Step
 */

const PACKAGE = "packages/sonometer";
const WASM = "target/wasm32-unknown-unknown/release/sonometer_wasm.wasm";

/** @type {(program: string, ...args: string[]) => Action} */
export const command =
  (program, ...args) =>
  ({ root, env, stdio }) => {
    const result = spawnSync(program, args, {
      cwd: root,
      env,
      stdio,
      encoding: "utf8",
      maxBuffer: 64 * 1024 * 1024,
    });
    if (result.status === 0) return undefined;
    const why = result.signal === null ? result.error?.message : `killed by ${result.signal}`;
    return [
      `This failed: ${program} ${args.join(" ")}${why === undefined ? "" : ` (${why})`}`,
      result.stdout,
      result.stderr,
    ]
      .filter(Boolean)
      .join("\n");
  };

/**
 * Runs an action without the environment variables whose names match, because
 * they could make it pass over what it is there to check.
 * @type {(names: RegExp, action: Action) => Action}
 */
const without = (names, action) => (context) => {
  const env = Object.entries(context.env).filter(([name]) => !names.test(name));
  return action({ ...context, env: Object.fromEntries(env) });
};

/** @type {(name: string, ...args: string[]) => Action} */
const runInstalled = (name, ...args) => command(join("node_modules", ".bin", name), ...args);

/** @type {Action} */
const checkTools = ({ root, env }) => {
  const problems = toolProblems(readPins(root), findTools(root, env));
  return problems.length === 0 ? undefined : problems.join("\n");
};

/** @type {Action} */
const removeOldOutput = ({ root }) => {
  for (const folder of ["dist", "types", "wasm"]) {
    rmSync(join(root, PACKAGE, folder), { recursive: true, force: true });
  }
  return undefined;
};

/**
 * Builds the core for WebAssembly. Rust keeps the path of each source file for
 * its error messages, and those of this machine have no place in the package.
 * @type {Action}
 */
const buildWasm = (context) => {
  const { root, env } = context;
  /** @param {string[]} args */
  const rustc = (...args) =>
    spawnSync("rustc", args, { cwd: root, env, encoding: "utf8" }).stdout ?? "";
  const commit = /^commit-hash: (\w+)$/m.exec(rustc("-vV"))?.[1];
  const sysroot = rustc("--print", "sysroot").trim();
  if (commit === undefined || sysroot === "") return "rustc didn't say where it is installed.";
  const flags = [
    [env.CARGO_HOME ?? join(homedir(), ".cargo"), "/cargo"],
    [root, "/sonometer"],
    // Only with rustup's `rust-src`. Without it, the compiler writes this itself.
    [join(sysroot, "lib/rustlib/src/rust"), `/rustc/${commit}`],
  ].map(([from, to]) => `--remap-path-prefix=${from}=${to}`);
  const build = command(
    ...["cargo", "build", "--locked", "--release", "--package", "sonometer-wasm"],
    // Without this, a person's own cargo settings decide where the output goes.
    ...["--target", "wasm32-unknown-unknown", "--target-dir", "target"],
  );
  // The one variable that comes before all others, and allows a space in a path.
  return build({ ...context, env: { ...env, CARGO_ENCODED_RUSTFLAGS: flags.join("\x1f") } });
};

/**
 * wasm-bindgen writes CommonJS for Node, inside a package of ES modules.
 * @type {Action}
 */
const markWasmAsCommonJs = ({ root }) => {
  writeFileSync(join(root, PACKAGE, "wasm", "package.json"), '{ "type": "commonjs" }\n');
  return undefined;
};

const NOT_OURS = /(^|\/)(node_modules|\.git)$|^target$|^packages\/[^/]+\/(dist|types|wasm)$/;

/**
 * Every file in the repository, leaving out what is installed or built.
 * @param {string} root
 * @param {string} folder
 * @returns {string[]} paths from the root
 */
function filesIn(root, folder = "") {
  return readdirSync(join(root, folder), { withFileTypes: true }).flatMap((entry) => {
    const path = folder === "" ? entry.name : `${folder}/${entry.name}`;
    if (NOT_OURS.test(path)) return [];
    return entry.isDirectory() ? filesIn(root, path) : [path];
  });
}

const LOOKS_LIKE_A_TEST = /(^|[/._-])(tests?|specs?)\.[cm]?[jt]sx?$/i;
const RUNS = /^[^[\]{}()*?!\\]+\.test\.[cm]?[jt]s$/;

const CODE = /\.[cm]?[jt]sx?$/;
const USES_NODE_TEST = /\b(from|import|require)[\s(]*["']node:test["']/;

/** @type {Action} */
const refuseTestsThatWouldNotRun = ({ root }) => {
  /** @param {string} file */
  const isTest = (file) =>
    LOOKS_LIKE_A_TEST.test(file) ||
    (CODE.test(file) && USES_NODE_TEST.test(readFileSync(join(root, file), "utf8")));
  const wrong = filesIn(root).filter((file) => !RUNS.test(file) && isTest(file));
  if (wrong.length === 0) return undefined;
  return `These look like tests but would never run:\n${wrong.join("\n")}\nEnd each name in .test.ts or .test.mjs, and keep brackets, braces and * ? ! \\ out of its path.`;
};

/**
 * Names every test file, because `node --test` passes when a pattern matches
 * none. It reads each name as a pattern too, which is why some are refused.
 * @type {Action}
 */
const testTypeScript = (context) => {
  const files = filesIn(context.root).filter((file) => RUNS.test(file));
  if (files.length === 0) return "It found no TypeScript tests to run.";
  return command(process.execPath, "--test", ...files)(context);
};

/** @type {(...args: string[]) => Action} */
const clippy = (...args) =>
  without(
    /RUSTFLAGS$/,
    command("cargo", "clippy", "--locked", "--workspace", ...args, "--", "-D", "warnings"),
  );

/** @type {Step[]} */
export const STEPS = [
  { name: "tools", actions: [checkTools] },
  {
    name: "install",
    actions: [
      command("pnpm", "install", "--frozen-lockfile"),
      command("cargo", "fetch", "--locked"),
    ],
  },
  {
    name: "formatting and lints",
    actions: [
      command("cargo", "fmt", "--all", "--check"),
      clippy("--all-targets"),
      // As it is packaged, because some code is only there in one of the two.
      clippy("--release", "--target", "wasm32-unknown-unknown"),
      runInstalled("biome", "ci", "--error-on-warnings"),
    ],
  },
  {
    name: "build",
    actions: [
      removeOldOutput,
      buildWasm,
      command("wasm-bindgen", "--target", "nodejs", "--out-dir", join(PACKAGE, "wasm"), WASM),
      markWasmAsCommonJs,
      command(
        ...["cargo", "run", "--locked", "--package", "sonometer-types", "--"],
        join(PACKAGE, "types"),
      ),
      runInstalled("tsc", "--project", join(PACKAGE, "tsconfig.build.json")),
    ],
  },
  {
    name: "types",
    actions: [
      runInstalled("tsc", "--project", PACKAGE),
      runInstalled("tsc", "--project", "scripts"),
    ],
  },
  {
    name: "tests",
    actions: [
      refuseTestsThatWouldNotRun,
      without(/^CARGO_TARGET_.*_RUNNER$/, command("cargo", "test", "--locked", "--workspace")),
      without(/^NODE_(OPTIONS|TEST_CONTEXT)$/, testTypeScript),
    ],
  },
];

/**
 * Runs steps in order and stops at the first problem.
 * @param {Step[]} steps
 * @param {Context} context
 * @param {(line: string) => void} say
 * @returns {boolean} whether every step passed
 */
export function runSteps(steps, context, say) {
  for (const [index, { name, actions }] of steps.entries()) {
    const place = `step ${index + 1} of ${steps.length}: ${name}`;
    say(`\n== ${place}`);
    for (const action of actions) {
      const problem = action(context);
      if (problem !== undefined) {
        say(`${problem}\n\npnpm verify stopped at ${place}`);
        return false;
      }
    }
  }
  return true;
}

if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const root = dirname(dirname(fileURLToPath(import.meta.url)));
  const passed = runSteps(STEPS, { root, env: process.env, stdio: "inherit" }, console.error);
  if (passed) console.error("\npnpm verify passed: everything works.");
  process.exitCode = passed ? 0 : 1;
}
