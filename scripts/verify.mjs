// `pnpm verify`: one command that says whether everything works. This file must
// start on an old Node, so that its first step can say Node is old.
import { spawnSync } from "node:child_process";
import { readdirSync, realpathSync, rmSync, writeFileSync } from "node:fs";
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

/** @type {(name: string, ...args: string[]) => Action} */
const runInstalled = (name, ...args) => command(join("node_modules", ".bin", name), ...args);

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

const NOT_OURS = /(^|\/)(node_modules|\.git)$|^target$|^packages\/[^/]+\/(dist|wasm)$/;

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

/**
 * Names every test file, because `node --test` passes when a pattern matches
 * none. It also passes, running nothing, when NODE_TEST_CONTEXT is set.
 * @type {Action}
 */
const testTypeScript = (context) => {
  const files = filesIn(context.root).filter((file) =>
    /[._-](test|spec)\.[cm]?[jt]sx?$/.test(file),
  );
  const wrong = files.filter((file) => !/\.test\.[cm]?[jt]s$/.test(file));
  if (wrong.length > 0) {
    return `These look like tests but would never run. End their names in .test.ts or .test.mjs:\n${wrong.join("\n")}`;
  }
  if (files.length === 0) return "It found no TypeScript tests to run.";
  const { NODE_TEST_CONTEXT: _, ...env } = context.env;
  return command(process.execPath, "--test", ...files)({ ...context, env });
};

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
      command(
        "cargo",
        "clippy",
        "--locked",
        "--workspace",
        "--all-targets",
        "--",
        "-D",
        "warnings",
      ),
      runInstalled("biome", "ci", "--error-on-warnings"),
    ],
  },
  {
    name: "build",
    actions: [
      removeOldOutput,
      command(
        ...["cargo", "build", "--locked", "--release", "--package", "sonometer-wasm"],
        // Without this, a person's own cargo settings decide where the output goes.
        ...["--target", "wasm32-unknown-unknown", "--target-dir", "target"],
      ),
      command("wasm-bindgen", "--target", "nodejs", "--out-dir", join(PACKAGE, "wasm"), WASM),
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
  { name: "tests", actions: [command("cargo", "test", "--locked", "--workspace"), testTypeScript] },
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
