// The notices that go with the packed file. The WebAssembly holds code of other
// people's crates, and their licences ask for their text to travel with it.
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";

/**
 * The parts of what `cargo metadata` prints that are read here.
 * @typedef {{ id: string, name: string, version: string, license: string | null, authors: string[], source: string | null, manifest_path: string, targets: { kind: string[] }[] }} Package
 * @typedef {{ id: string, deps: { pkg: string, dep_kinds: { kind: string | null }[] }[] }} Node
 * @typedef {{ packages: Package[], resolve: { nodes: Node[] } }} Metadata
 */

/**
 * Other people's crates whose code can end up in what is built from one crate.
 * A crate that only runs while another is compiled is left out, with all that
 * it needs.
 * @param {Metadata} metadata
 * @param {string} name of the crate that is built
 * @returns {Package[]} by name and version
 */
export function cratesBuiltInto({ packages, resolve }, name) {
  const byId = new Map(packages.map((it) => [it.id, it]));
  const needs = new Map(resolve.nodes.map((it) => [it.id, it.deps]));
  /** @type {Set<Package>} */
  const found = new Set();
  /** @param {Package | undefined} crate */
  const visit = (crate) => {
    if (crate === undefined) throw new Error("cargo names a crate and doesn't describe it.");
    if (found.has(crate) || crate.targets.some(({ kind }) => kind.includes("proc-macro"))) return;
    found.add(crate);
    for (const { pkg, dep_kinds } of needs.get(crate.id) ?? []) {
      if (dep_kinds.some(({ kind }) => kind === null)) visit(byId.get(pkg));
    }
  };
  visit(packages.find((it) => it.name === name));
  /** @param {Package} crate */
  const key = (crate) => `${crate.name} ${crate.version}`;
  return [...found]
    .filter(({ source }) => source !== null)
    .sort((a, b) => (key(a) < key(b) ? -1 : 1));
}

const LICENCE_FILE = /^(licen[cs]e|unlicense|copying|copyright|notice)/i;

/**
 * The licence texts that a crate brings along. Under MIT, one that brings none
 * gets the text of MIT with its authors.
 * @param {Package} crate
 * @param {string} mit the text of MIT, with a line for the copyright to fill in
 * @returns {string[]}
 */
export function licenceTexts(crate, mit) {
  const folder = dirname(crate.manifest_path);
  const texts = readdirSync(folder, { withFileTypes: true })
    .filter((entry) => entry.isFile() && LICENCE_FILE.test(entry.name))
    .map(({ name }) => name)
    .sort()
    .map((name) => readFileSync(join(folder, name), "utf8"));
  if (texts.length > 0) return texts;
  const blank = "Copyright (c) <year> <copyright holders>";
  if (crate.license !== "MIT" || crate.authors.length === 0 || !mit.includes(blank)) {
    throw new Error(
      `The crate ${crate.name} ${crate.version} brings no licence text, so the notices can't be complete. Its licence is ${crate.license ?? "not named"}.`,
    );
  }
  return [mit.replace(blank, () => `Copyright (c) ${crate.authors.join(", ")}`)];
}

/**
 * What rustup installs with the compiler: the text of MIT, and where the page
 * with the notices of the standard library is.
 * @param {string} sysroot
 */
export function rustNotices(sysroot) {
  const docs = join(sysroot, "share/doc/rust");
  const mit = join(docs, "licenses/MIT.txt");
  const page = join(docs, "COPYRIGHT-library.html");
  for (const file of [mit, page]) {
    if (!existsSync(file)) {
      throw new Error(
        `Rust's own notices aren't installed: there is no ${file}. Install this toolchain again with rustup.`,
      );
    }
  }
  return { mit: readFileSync(mit, "utf8"), page };
}

/**
 * Every crate with its licence, then each text once, with the crates it is for.
 * @param {{ crate: Package, texts: string[] }[]} notices
 * @returns {string}
 */
export function noticesPage(notices) {
  /** @type {Map<string, string[]>} */
  const crates = new Map();
  for (const { crate, texts } of notices) {
    for (const text of new Set(texts.map((it) => it.trim()))) {
      crates.set(text, [...(crates.get(text) ?? []), `${crate.name} ${crate.version}`]);
    }
  }
  const list = notices.map(
    ({ crate }) => `  ${crate.name} ${crate.version}: ${crate.license ?? "see its text"}`,
  );
  return [
    "Sonometer's WebAssembly is built from its own code and from these Rust crates.",
    "Each crate belongs to its authors and stays under its own licence.",
    "",
    ...list,
    "",
    ...[...crates].flatMap(([text, names]) => [
      "=".repeat(80),
      `For ${names.join(", ")}:`,
      "",
      text,
      "",
    ]),
  ].join("\n");
}
