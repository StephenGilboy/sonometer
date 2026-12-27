// `node scripts/pack.mjs <folder>`: builds Sonometer and packs it into one file
// that another repository can install without a network.
import { execFileSync } from "node:child_process";
import {
  cpSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { cratesBuiltInto, licenceTexts, noticesPage } from "./notices.mjs";
import { runSteps, STEPS } from "./verify.mjs";

const PACKAGE = "packages/sonometer";

/**
 * Packs what is built. It works in a temporary folder, so that nothing is
 * added to the repository.
 * @param {string} root of the repository
 * @param {string} folder where the file goes
 * @returns {string} the path of the file
 */
export function pack(root, folder) {
  const source = join(root, PACKAGE);
  const { name, version, bundledDependencies } = JSON.parse(
    readFileSync(join(source, "package.json"), "utf8"),
  );
  const staged = mkdtempSync(join(tmpdir(), "sonometer-pack-"));
  try {
    for (const part of ["package.json", "dist", "skills", "wasm"]) {
      cpSync(join(source, part), join(staged, part), { recursive: true });
    }
    for (const licence of ["LICENSE", "LICENSE-CONTENT"]) {
      cpSync(join(root, licence), join(staged, licence));
    }
    for (const bundled of bundledDependencies) {
      // pnpm installs a link, and the file needs what it leads to.
      const from = realpathSync(join(source, "node_modules", bundled));
      cpSync(from, join(staged, "node_modules", bundled), { recursive: true });
    }
    writeNotices(root, join(staged, "notices"));
    mkdirSync(folder, { recursive: true });
    execFileSync("pnpm", ["pack", "--pack-destination", resolve(folder)], {
      cwd: staged,
      stdio: "pipe",
    });
  } finally {
    rmSync(staged, { recursive: true, force: true });
  }
  return join(resolve(folder), `${name}-${version}.tgz`);
}

/**
 * @param {string} root
 * @param {string} folder
 */
function writeNotices(root, folder) {
  /** @param {string} program @param {string[]} args */
  const ask = (program, ...args) =>
    execFileSync(program, args, { cwd: root, encoding: "utf8", maxBuffer: 64 * 1024 * 1024 });
  const metadata = JSON.parse(
    ask(
      ...["cargo", "metadata", "--locked", "--offline", "--format-version", "1"],
      ...["--filter-platform", "wasm32-unknown-unknown"],
    ),
  );
  // rustup installs these with the compiler.
  const docs = join(ask("rustc", "--print", "sysroot").trim(), "share/doc/rust");
  const mit = readFileSync(join(docs, "licenses/MIT.txt"), "utf8");
  const notices = cratesBuiltInto(metadata, "sonometer-wasm").map((crate) => ({
    crate,
    texts: licenceTexts(crate, mit),
  }));
  mkdirSync(folder);
  writeFileSync(join(folder, "crates.txt"), noticesPage(notices));
  cpSync(join(docs, "COPYRIGHT-library.html"), join(folder, "rust-standard-library.html"));
}

/**
 * Builds as `pnpm verify` does, so that an old build is never packed.
 * @param {string} root
 */
export function build(root) {
  const steps = STEPS.slice(0, STEPS.findIndex(({ name }) => name === "build") + 1);
  return runSteps(steps, { root, env: process.env, stdio: "inherit" }, console.error);
}

if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const root = join(import.meta.dirname, "..");
  const [folder, ...more] = process.argv.slice(2);
  if (folder === undefined || folder.startsWith("-") || more.length > 0) {
    console.error("Usage: node scripts/pack.mjs <folder to put the file in>");
    process.exitCode = 2;
  } else if (build(root)) {
    console.log(pack(root, folder));
  } else {
    process.exitCode = 1;
  }
}
