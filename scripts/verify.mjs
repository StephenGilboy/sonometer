// `pnpm verify`: one command that says whether everything works. This file must
// start on an old Node, so that its first step can say Node is old.
import { spawnSync } from "node:child_process";
import { existsSync, readdirSync, realpathSync, rmSync, writeFileSync } from "node:fs";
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

/** @type {(command: string, ...args: string[]) => Action} */
const run =
  (command, ...args) =>
  ({ root, env, stdio }) => {
    const result = spawnSync(command, args, {
      cwd: root,
      env,
      stdio,
      encoding: "utf8",
      maxBuffer: 64 * 1024 * 1024,
    });
    if (result.status === 0) return undefined;
    const why = result.error === undefined ? "" : ` (${result.error.message})`;
    return [`This failed: ${command} ${args.join(" ")}${why}`, result.stdout, result.stderr]
      .filter(Boolean)
      .join("\n");
  };

/** @type {(name: string, ...args: string[]) => Action} */
const runInstalled = (name, ...args) => run(join("node_modules", ".bin", name), ...args);

/** @type {Action} */
const checkTools = ({ root, env }) => {
  const problems = toolProblems(readPins(root), findTools(root, env));
  return problems.length === 0 ? undefined : problems.join("\n");
};

/** @type {Action} */
const removeOldOutput = ({ root }) => {
  for (const folder of ["dist", "wasm"]) {
    rmSync(join(root, PACKAGE, folder), { recursive: true, force: true });
  }
  return undefined;
};

/**
 * wasm-bindgen writes CommonJS for Node, inside a package of ES modules.
 * @type {Action}
 */
const markWasmAsCommonJs = ({ root }) => {
  writeFileSync(join(root, PACKAGE, "wasm", "package.json"), '{ "type": "commonjs" }\n');
  return undefined;
};

/**
 * Names every test file, because `node --test` passes when a pattern matches none.
 * @type {Action}
 */
const testTypeScript = (context) => {
  const packages = readdirSync(join(context.root, "packages")).map((name) =>
    join("packages", name, "test"),
  );
  const files = ["scripts", ...packages]
    .filter((folder) => existsSync(join(context.root, folder)))
    .flatMap((folder) => readdirSync(join(context.root, folder)).map((file) => join(folder, file)))
    .filter((file) => /\.test\.(ts|mjs)$/.test(file));
  if (files.length === 0) return "It found no TypeScript tests to run.";
  return run(process.execPath, "--test", ...files)(context);
};

/** @type {Step[]} */
export const STEPS = [
  { name: "tools", actions: [checkTools] },
  {
    name: "install",
    actions: [run("pnpm", "install", "--frozen-lockfile"), run("cargo", "fetch", "--locked")],
  },
  {
    name: "formatting and lints",
    actions: [
      run("cargo", "fmt", "--all", "--check"),
      run("cargo", "clippy", "--locked", "--workspace", "--all-targets", "--", "-D", "warnings"),
      runInstalled("biome", "ci", "--error-on-warnings"),
    ],
  },
  {
    name: "build",
    actions: [
      removeOldOutput,
      run(
        ...["cargo", "build", "--locked", "--release", "--package", "sonometer-wasm"],
        ...["--target", "wasm32-unknown-unknown"],
      ),
      run("wasm-bindgen", "--target", "nodejs", "--out-dir", join(PACKAGE, "wasm"), WASM),
      markWasmAsCommonJs,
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
  { name: "tests", actions: [run("cargo", "test", "--locked", "--workspace"), testTypeScript] },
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
