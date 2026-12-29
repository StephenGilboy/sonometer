// `node scripts/pack.mjs <folder>`: builds Sonometer and packs it into one file
// that another repository can install without a network.
import { execFileSync } from "node:child_process";
import {
  cpSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  realpathSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, relative, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { cratesBuiltInto, licenceTexts, noticesPage, rustNotices } from "./notices.mjs";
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
    // Of the types, only those of the contract that an adapter keeps.
    for (const part of ["package.json", "dist", "types/adapter.d.ts", "wasm"]) {
      cpSync(join(source, part), join(staged, part), { recursive: true });
    }
    copyKnown(root, `${PACKAGE}/skills`, join(staged, "skills"));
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
 * Copies a folder of the repository, unless it holds a file that git doesn't
 * know. A draft or a file with a secret would otherwise travel along unseen.
 * @param {string} root
 * @param {string} folder by its path from the root, with `/`
 * @param {string} to
 */
export function copyKnown(root, folder, to) {
  const list = ["ls-files", "--cached", "-z", "--", folder];
  const known = new Set(execFileSync("git", list, { cwd: root, encoding: "utf8" }).split("\0"));
  const strange = readdirSync(join(root, folder), { recursive: true, withFileTypes: true })
    .filter((entry) => !entry.isDirectory())
    .map((entry) => relative(root, join(entry.parentPath, entry.name)).split(sep).join("/"))
    .filter((file) => !known.has(file));
  if (strange.length > 0) {
    throw new Error(
      `git doesn't know these files, and they would be copied along:\n${strange.join("\n")}\nRemove them, or add them with \`git add\`.`,
    );
  }
  cpSync(join(root, folder), to, { recursive: true });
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
  const { mit, page } = rustNotices(ask("rustc", "--print", "sysroot").trim());
  const notices = cratesBuiltInto(metadata, "sonometer-wasm").map((crate) => ({
    crate,
    texts: licenceTexts(crate, mit),
  }));
  mkdirSync(folder);
  writeFileSync(join(folder, "crates.txt"), noticesPage(notices));
  cpSync(page, join(folder, "rust-standard-library.html"));
}

/**
 * The steps of `pnpm verify` up to the build.
 * @param {typeof STEPS} steps
 */
export function stepsToBuild(steps) {
  const last = steps.findIndex(({ name }) => name === "build");
  if (last === -1) throw new Error('No step is called "build", so nothing would be built.');
  return steps.slice(0, last + 1);
}

/**
 * Builds as `pnpm verify` does, so that an old build is never packed, and then
 * does the work. What goes wrong is said without a stack trace.
 * @param {string} root
 * @param {() => string} work what it answers is printed
 * @param {typeof STEPS} [steps]
 * @returns {number} the exit code
 */
export function buildThen(root, work, steps = STEPS) {
  try {
    // Asked first, because the work may write inside the repository.
    const status = ["status", "--porcelain"];
    const changes = execFileSync("git", status, { cwd: root, encoding: "utf8" }).trimEnd();
    const context = /** @type {const} */ ({ root, env: process.env, stdio: "inherit" });
    if (!runSteps(stepsToBuild(steps), context, console.error)) return 1;
    console.log(work());
    if (changes !== "") {
      console.error(`\nIt was made with changes that aren't committed:\n${changes}`);
    }
    return 0;
  } catch (error) {
    console.error(error instanceof Error ? error.message : error);
    return 1;
  }
}

if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  // `import.meta.dirname` isn't there on an old Node, which step 1 names.
  const root = join(fileURLToPath(import.meta.url), "../..");
  const [folder, ...more] = process.argv.slice(2);
  if (folder === undefined || folder.startsWith("-") || more.length > 0) {
    console.error("Usage: node scripts/pack.mjs <folder to put the file in>");
    process.exitCode = 2;
  } else if (statSync(folder, { throwIfNoEntry: false })?.isDirectory() === false) {
    console.error("There is a file in the way.");
    process.exitCode = 2;
  } else {
    process.exitCode = buildThen(root, () => pack(root, folder));
  }
}
