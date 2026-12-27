import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { after, before, describe, test } from "node:test";
import { REPOSITORY, temporaryFolder } from "./copy.mjs";
import { cratesBuiltInto, licenceTexts, noticesPage } from "./notices.mjs";
import { pack } from "./pack.mjs";

const PACKAGE = join(REPOSITORY, "packages/sonometer");

/** @param {string} folder @returns {string[]} every file in it, by its path from there */
const filesIn = (folder) =>
  readdirSync(folder, { recursive: true, withFileTypes: true })
    .filter((entry) => !entry.isDirectory())
    .map((entry) => join(entry.parentPath, entry.name).slice(folder.length + 1))
    .sort();

describe("the packed file", () => {
  /** @type {(() => void)[]} */
  const cleanups = [];
  after(() => {
    for (const clean of cleanups) clean();
  });
  /** @type {string} */
  let packed;
  /** @type {string[]} */
  let files;
  /** @param {string} file */
  const read = (file) => readFileSync(join(packed, file), "utf8");
  /** @param {string} folder @returns {string[]} */
  const below = (folder) =>
    files.filter((it) => it.startsWith(`${folder}/`)).map((it) => it.slice(folder.length + 1));

  before(() => {
    const folder = temporaryFolder({ after: (clean) => cleanups.push(clean) });
    const file = pack(REPOSITORY, join(folder, "made/for/it"));
    assert.equal(file, join(folder, "made/for/it/sonometer-0.0.0.tgz"));
    execFileSync("tar", ["-xzf", file, "-C", folder]);
    packed = join(folder, "package");
    files = filesIn(packed);
  });

  test("it holds these at its top, and nothing else", () => {
    assert.deepEqual(readdirSync(packed).sort(), [
      ...["LICENSE", "LICENSE-CONTENT", "dist", "node_modules", "notices"],
      ...["package.json", "skills", "wasm"],
    ]);
  });

  test("it holds one built file for each source file that isn't a test", () => {
    const sources = filesIn(join(PACKAGE, "src")).filter((it) => !/\.test\./.test(it));
    assert.ok(sources.includes("cli.ts"));
    assert.deepEqual(
      below("dist"),
      sources.map((it) => it.replace(/\.ts$/, ".js")),
    );
    assert.deepEqual(below("wasm"), filesIn(join(PACKAGE, "wasm")));
    assert.ok(below("wasm").includes("sonometer_wasm_bg.wasm"));
  });

  test("it holds both licence files and the skills as the repository has them", () => {
    for (const licence of ["LICENSE", "LICENSE-CONTENT"]) {
      assert.equal(read(licence), readFileSync(join(REPOSITORY, licence), "utf8"));
    }
    assert.equal(below("skills").length, 4);
    for (const file of filesIn(join(PACKAGE, "skills"))) {
      assert.equal(read(`skills/${file}`), readFileSync(join(PACKAGE, "skills", file), "utf8"));
    }
  });

  test("it holds the TOML parser with its own licence, and no other package", () => {
    const { dependencies, private: unpublished } = JSON.parse(read("package.json"));
    assert.deepEqual(readdirSync(join(packed, "node_modules")), Object.keys(dependencies));
    assert.deepEqual(Object.keys(dependencies), ["smol-toml"]);
    assert.match(read("node_modules/smol-toml/LICENSE"), /Redistributions in binary form must/);
    assert.equal(unpublished, true);
  });

  test("it holds no source, test, fixture or link", () => {
    const wrong = /\.(rs|[cm]?ts)$|(^|\/)(src|tests?|fixtures|types)\/|\.test\.|harbour-desk/;
    const ours = files.filter((it) => !it.startsWith("node_modules/") && !it.endsWith(".d.ts"));
    assert.deepEqual(
      ours.filter((it) => wrong.test(it)),
      [],
    );
    const links = readdirSync(packed, { recursive: true, withFileTypes: true });
    assert.deepEqual(
      links.filter((it) => it.isSymbolicLink()),
      [],
    );
  });

  test("it names every crate that is in the WebAssembly, with a licence text", () => {
    const tree = execFileSync(
      "cargo",
      [
        ...["tree", "--locked", "--offline", "--package", "sonometer-wasm", "--prefix", "none"],
        ...["--target", "wasm32-unknown-unknown", "--edges", "normal,no-proc-macro"],
        ...["--format", "{p}"],
      ],
      { cwd: REPOSITORY, encoding: "utf8" },
    );
    const crates = new Set(
      [...tree.matchAll(/^(\S+) v(\S+)/gm)]
        .map(([, name, version]) => `${name} ${version}`)
        .filter((it) => !it.startsWith("sonometer-")),
    );
    assert.ok(crates.size > 10);
    const page = read("notices/crates.txt");
    const [list = "", ...texts] = page.split(/^={80}$/m);
    assert.deepEqual(
      [...list.matchAll(/^ {2}(\S+ \S+): \S/gm)].map(([, crate]) => crate),
      [...crates].sort(),
    );
    const named = texts.flatMap((it) => /^For (.*):$/m.exec(it)?.[1]?.split(", ") ?? []);
    assert.deepEqual(new Set(named), crates);
    assert.match(page, /^Copyright \(c\) 2016 Michael Ma$/m);
    assert.ok(!page.includes("<copyright holders>"));
  });

  test("it holds the notices of Rust's standard library", () => {
    const page = read("notices/rust-standard-library.html");
    assert.match(page, /Copyright notices for The Rust Standard Library/);
    assert.match(page, /dlmalloc/);
  });

  test("it names no path of the machine that built it, apart from the WebAssembly", () => {
    const cargo = process.env.CARGO_HOME ?? join(homedir(), ".cargo");
    for (const file of files.filter((it) => !it.endsWith(".wasm"))) {
      const text = read(file);
      for (const path of [REPOSITORY, cargo, "sonometer-pack-"]) {
        assert.ok(!text.includes(path), `${file} names ${path}`);
      }
    }
  });
});

test("packing leaves nothing behind, also when it fails", (t) => {
  const folder = temporaryFolder(t);
  const temporary = join(folder, "tmp");
  mkdirSync(temporary);
  const script = `import { pack } from ${JSON.stringify(join(import.meta.dirname, "pack.mjs"))};
    pack(${JSON.stringify(REPOSITORY)}, "here");`;
  /** @param {NodeJS.ProcessEnv} env */
  const run = (env) =>
    spawnSync(process.execPath, ["--input-type=module", "--eval", script], {
      cwd: folder,
      env: { ...process.env, TMPDIR: temporary, ...env },
      encoding: "utf8",
    });
  assert.equal(run({}).status, 0);
  assert.deepEqual(readdirSync(join(folder, "here")), ["sonometer-0.0.0.tgz"]);
  assert.deepEqual(readdirSync(temporary), []);
  assert.notEqual(run({ PATH: "" }).status, 0);
  assert.deepEqual(readdirSync(temporary), []);
});

test("without one folder to put the file in, it says how to use it and builds nothing", () => {
  for (const args of [[], ["--help"], ["a", "b"]]) {
    const command = [join(REPOSITORY, "scripts/pack.mjs"), ...args];
    const { status, stdout, stderr } = spawnSync(process.execPath, command, { encoding: "utf8" });
    assert.deepEqual([status, stdout], [2, ""]);
    assert.equal(stderr, "Usage: node scripts/pack.mjs <folder to put the file in>\n");
  }
});

/**
 * @param {string} name
 * @param {Partial<import("./notices.mjs").Package>} [more]
 * @returns {import("./notices.mjs").Package}
 */
const crate = (name, more = {}) => ({
  ...{ id: name, name, version: "1.0.0", license: "MIT", authors: ["Ada"], source: "registry" },
  ...{ manifest_path: `/${name}/Cargo.toml`, targets: [{ kind: ["lib"] }], ...more },
});

test("a crate that only runs while another is compiled is not in the notices", () => {
  /** @param {string} pkg @param {(string | null)[]} kinds */
  const needs = (pkg, ...kinds) => ({ pkg, dep_kinds: kinds.map((kind) => ({ kind })) });
  const metadata = {
    packages: [
      crate("ours", { source: null }),
      crate("z"),
      crate("a"),
      crate("both"),
      crate("macro", { targets: [{ kind: ["proc-macro"] }] }),
      ...["of-macro", "for-build", "for-tests", "elsewhere"].map((it) => crate(it)),
    ],
    resolve: {
      nodes: [
        {
          id: "ours",
          deps: [
            ...[needs("z", null), needs("macro", null), needs("both", "build", null)],
            ...[needs("for-build", "build"), needs("for-tests", "dev")],
          ],
        },
        { id: "z", deps: [needs("a", null)] },
        { id: "a", deps: [needs("z", null)] },
        { id: "macro", deps: [needs("of-macro", null)] },
      ],
    },
  };
  const names = cratesBuiltInto(metadata, "ours").map(({ name }) => name);
  assert.deepEqual(names, ["a", "both", "z"]);
  assert.throws(() => cratesBuiltInto(metadata, "gone"), /doesn't describe it/);
});

test("a crate with no licence text gets the text of MIT, or stops the packing", (t) => {
  const folder = temporaryFolder(t);
  const manifest_path = join(folder, "Cargo.toml");
  const mit = "MIT License\n\nCopyright (c) <year> <copyright holders>\n\nPermission";
  const filled = "MIT License\n\nCopyright (c) Ada, Bo\n\nPermission";
  const authors = ["Ada", "Bo"];
  assert.deepEqual(licenceTexts(crate("a", { manifest_path, authors }), mit), [filled]);
  const says = /The crate a 1\.0\.0 brings no licence text, .* Its licence is /;
  for (const license of ["Apache-2.0", "MIT AND Zlib", null]) {
    assert.throws(() => licenceTexts(crate("a", { manifest_path, license }), mit), says);
  }
  assert.throws(() => licenceTexts(crate("a", { manifest_path, authors: [] }), mit), says);
  assert.throws(() => licenceTexts(crate("a", { manifest_path }), "MIT License"), says);
  // Its own texts come first, whatever its licence is.
  const own = ["COPYING", "COPYRIGHT", "LICENCE.txt", "LICENSE-MIT", "NOTICE", "UNLICENSE"];
  for (const file of own) writeFileSync(join(folder, file), file);
  writeFileSync(join(folder, "README.md"), "no licence");
  mkdirSync(join(folder, "licenses"));
  assert.deepEqual(licenceTexts(crate("a", { manifest_path, license: null }), mit), own);
});

test("a licence text that several crates share is there once, with their names", () => {
  const page = noticesPage([
    { crate: crate("a"), texts: ["Shared\n", "Shared"] },
    { crate: crate("b", { license: null }), texts: ["Own", "Shared"] },
  ]);
  const line = "=".repeat(80);
  assert.equal(page.split(line).length, 3);
  assert.ok(page.includes("\n  a 1.0.0: MIT\n  b 1.0.0: see its text\n"));
  assert.ok(
    page.endsWith(`${line}\nFor a 1.0.0, b 1.0.0:\n\nShared\n\n${line}\nFor b 1.0.0:\n\nOwn\n`),
  );
});
