// The tools a build needs: which versions the repository pins, and which are
// here. This file must start on an old Node, so that it can say Node is old.
import { spawnSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";

const WASM_TARGET = "wasm32-unknown-unknown";

/**
 * A version is undefined when it could not be read.
 * @typedef {{ node: string | undefined, pnpm: string | undefined, rust: string | undefined, bindgen: string | undefined }} Versions
 * @typedef {Versions & { missingRustParts: string[], clone: "full" | "shallow" | "unknown" }} Found
 */

/** @type {{ key: keyof Versions, name: string, pinnedIn: string, howToGet: (version: string) => string }[]} */
const TOOLS = [
  {
    key: "node",
    name: "Node",
    pinnedIn: "package.json",
    howToGet: (version) => `Download it from https://nodejs.org/dist/v${version}/`,
  },
  {
    key: "pnpm",
    name: "pnpm",
    pinnedIn: "package.json",
    howToGet: (version) => `Run: npm install --global --allow-scripts=pnpm pnpm@${version}`,
  },
  {
    key: "rust",
    name: "Rust",
    pinnedIn: "rust-toolchain.toml",
    howToGet: (version) =>
      `Run: rustup toolchain install ${version} --component rustfmt --component clippy --target ${WASM_TARGET} (rustup itself is at https://rustup.rs)`,
  },
  {
    key: "bindgen",
    name: "wasm-bindgen",
    pinnedIn: "Cargo.toml",
    howToGet: (version) => `Run: cargo install --locked wasm-bindgen-cli --version ${version}`,
  },
];

/**
 * @param {string} text
 * @param {RegExp} pattern with the version as its first group
 */
function versionIn(text, pattern) {
  const match = pattern.exec(text);
  return match === null ? undefined : match[1];
}

/**
 * The versions the repository pins, each from the one place it is written.
 * @param {string} root
 * @returns {Versions}
 */
export function readPins(root) {
  const manifest = JSON.parse(readFileSync(join(root, "package.json"), "utf8"));
  const engines = manifest.devEngines ?? {};
  const exact = /^(\d+\.\d+\.\d+)$/;
  return {
    node: versionIn(String(engines.runtime?.version), exact),
    pnpm: versionIn(String(engines.packageManager?.version), exact),
    rust: versionIn(
      readFileSync(join(root, "rust-toolchain.toml"), "utf8"),
      /^channel = "(\d+\.\d+\.\d+)"$/m,
    ),
    bindgen: versionIn(
      readFileSync(join(root, "Cargo.toml"), "utf8"),
      /^wasm-bindgen = "=(\d+\.\d+\.\d+)"$/m,
    ),
  };
}

/**
 * The tools on this machine. It installs nothing: rustup would otherwise
 * download a missing toolchain when asked for its version.
 * @param {string} root
 * @param {NodeJS.ProcessEnv} env
 * @returns {Found}
 */
export function findTools(root, env) {
  /** @param {string} command @param {string[]} args */
  const ask = (command, ...args) => {
    const answer = spawnSync(command, args, {
      cwd: root,
      env: { ...env, RUSTUP_AUTO_INSTALL: "0" },
      encoding: "utf8",
    });
    return answer.status === 0 ? answer.stdout.trim() : undefined;
  };

  const targetFolder = ask("rustc", "--print", "target-libdir", "--target", WASM_TARGET);
  /** @type {[string, boolean][]} */
  const rustParts = [
    ["rustfmt", ask("cargo", "fmt", "--version") !== undefined],
    ["clippy", ask("cargo", "clippy", "--version") !== undefined],
    [`the ${WASM_TARGET} target`, targetFolder !== undefined && existsSync(targetFolder)],
  ];
  const shallow = ask("git", "rev-parse", "--is-shallow-repository");

  return {
    node: process.versions.node,
    pnpm: ask("pnpm", "--version"),
    rust: versionIn(ask("rustc", "--version") ?? "", /^rustc (\S+)/),
    bindgen: versionIn(ask("wasm-bindgen", "--version") ?? "", /^wasm-bindgen (\S+)/),
    missingRustParts: rustParts.filter(([, here]) => !here).map(([name]) => name),
    clone: shallow === "false" ? "full" : shallow === "true" ? "shallow" : "unknown",
  };
}

/**
 * Everything wrong with the tools and the clone, as sentences.
 * @param {Versions} pins
 * @param {Found} found
 * @returns {string[]}
 */
export function toolProblems(pins, found) {
  const problems = TOOLS.flatMap(({ key, name, pinnedIn, howToGet }) => {
    const need = pins[key];
    const have = found[key];
    if (need === undefined) {
      return [`Could not read the version of ${name} this project needs from ${pinnedIn}.`];
    }
    if (have === need) return [];
    const start = have === undefined ? `You don't have ${name}` : `You have ${name} ${have}`;
    return [`${start}. This project needs ${need}.\n  ${howToGet(need)}`];
  });

  if (pins.rust !== undefined && found.rust === pins.rust && found.missingRustParts.length > 0) {
    const parts = found.missingRustParts.join(", ");
    problems.push(
      `Rust ${pins.rust} is here without ${parts}.\n  Run: rustup component add rustfmt clippy && rustup target add ${WASM_TARGET}`,
    );
  }
  if (found.clone === "shallow") {
    problems.push(
      "This clone is shallow: it holds only part of the history.\n  Run: git fetch --unshallow",
    );
  }
  if (found.clone === "unknown") {
    problems.push(
      "Could not tell whether this clone has the full history, because git gave no answer.\n  Run it from a git clone of the repository, with git installed.",
    );
  }
  return problems;
}
