import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import {
  cpSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { after, before, describe, test } from "node:test";
import { REPOSITORY, temporaryFolder } from "./copy.mjs";
import { kit } from "./kit.mjs";
import { cratesBuiltInto, licenceTexts, noticesPage, rustNotices } from "./notices.mjs";
import { buildThen, copyKnown, pack, stepsToBuild } from "./pack.mjs";
import { STEPS } from "./verify.mjs";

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
      ...["package.json", "skills", "types", "wasm"],
    ]);
  });

  test("it holds the types of an adapter, and they check one as it is written", (t) => {
    assert.deepEqual(below("types"), ["adapter.d.ts"]);
    const folder = temporaryFolder(t);
    cpSync(packed, join(folder, "node_modules/sonometer"), { recursive: true });
    // The one that the skill `run-an-eval` shows.
    const example = "fixtures/harbour-desk/.sonometer/adapters/the-chat.ts";
    const adapter = readFileSync(join(REPOSITORY, example), "utf8");
    /** @param {string} from @param {string} to what is wrong with it then */
    const mistakes = (from, to) => {
      assert.ok(adapter.includes(from));
      writeFileSync(join(folder, "the-chat.ts"), adapter.replace(from, to));
      // As a new project has it, and the packages of this one are not there.
      const options = ["--noEmit", "--strict", "--module", "nodenext", "--types", ""];
      const tsc = join(REPOSITORY, "node_modules/.bin/tsc");
      const { stdout } = spawnSync(tsc, [...options, "the-chat.ts"], {
        cwd: folder,
        encoding: "utf8",
      });
      return stdout;
    };
    assert.equal(mistakes("start(", "start("), "");
    assert.match(mistakes("start(", "begin("), /'begin' does not exist in type 'Adapter'/);
    const model = 'ask({ model: "model-b",';
    assert.match(mistakes("ask({", model), /'model' does not exist in type 'Request'/);
    assert.match(mistakes("last: true", "end: true"), /'last' is missing in type/);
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
    assert.equal(below("skills").length, 5);
    assert.ok(below("skills").includes("run-an-eval/SKILL.md"));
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

  test("it names no path of the machine that built it", () => {
    const cargo = process.env.CARGO_HOME ?? join(homedir(), ".cargo");
    for (const file of files) {
      const text = readFileSync(join(packed, file), "latin1");
      for (const path of [REPOSITORY, cargo, homedir(), "sonometer-pack-"]) {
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
  const file = join(REPOSITORY, "README.md");
  const command = [join(REPOSITORY, "scripts/pack.mjs"), file];
  const { status, stdout, stderr } = spawnSync(process.execPath, command, { encoding: "utf8" });
  assert.deepEqual([status, stdout, stderr], [2, "", "There is a file in the way.\n"]);
});

test("an old build is never packed: every step up to the build comes first", (t) => {
  const names = ["tools", "install", "formatting and lints", "build"];
  assert.deepEqual(
    stepsToBuild(STEPS).map(({ name }) => name),
    names,
  );
  assert.throws(() => stepsToBuild(STEPS.slice(0, 3)), /No step is called "build"/);

  /** @type {string[]} */
  const said = [];
  t.mock.method(console, "error", (/** @type {string} */ it) => said.push(it));
  const printed = t.mock.method(console, "log", () => {});
  const root = repositoryWith(t, { "a.txt": "a" });
  /** @type {string[]} */
  let order = [];
  /** @param {string} name @param {string} [problem] @returns {typeof STEPS[number]} */
  const step = (name, problem) => ({
    name,
    actions: [
      () => {
        order.push(name);
        return problem;
      },
    ],
  });
  const work = () => {
    order.push("work");
    return "made";
  };
  assert.equal(buildThen(root, work, [step("one"), step("build"), step("tests")]), 0);
  assert.deepEqual(order, ["one", "build", "work"]);
  assert.deepEqual(printed.mock.calls[0]?.arguments, ["made"]);
  assert.doesNotMatch(said.join("\n"), /committed/);

  for (const steps of [[step("one", "broken"), step("build")], [step("build", "broken")], []]) {
    order = [];
    assert.equal(buildThen(root, work, steps), 1);
    assert.ok(!order.includes("work"));
  }

  said.length = 0;
  const fails = () => {
    throw new Error("One sentence.");
  };
  assert.equal(buildThen(root, fails, [step("build")]), 1);
  assert.equal(said.at(-1), "One sentence.");

  // Both a changed file and a new one, but not what the work itself writes.
  writeFileSync(join(root, "a.txt"), "b");
  writeFileSync(join(root, "new.txt"), "");
  const writes = () => {
    writeFileSync(join(root, "made.tgz"), "");
    return "made";
  };
  assert.equal(buildThen(root, writes, [step("build")]), 0);
  assert.equal(
    said.at(-1),
    "\nIt was made with changes that aren't committed:\n M a.txt\n?? new.txt",
  );
});

/**
 * @param {import("node:test").TestContext} t
 * @param {Record<string, string>} files all of them committed
 */
function repositoryWith(t, files) {
  const root = temporaryFolder(t);
  for (const [file, text] of Object.entries(files)) {
    mkdirSync(dirname(join(root, file)), { recursive: true });
    writeFileSync(join(root, file), text);
  }
  /** @param {string[]} args */
  const git = (...args) => execFileSync("git", args, { cwd: root, stdio: "pipe" });
  git("init", "--quiet");
  git("add", "--all");
  const who = ["-c", "user.name=Test", "-c", "user.email=", "-c", "commit.gpgsign=false"];
  git(...who, "commit", "--quiet", "--message", "All");
  return root;
}

test("a file that git doesn't know is named, and nothing is copied", (t) => {
  const root = repositoryWith(t, {
    ...{ ".gitignore": ".env\n", "skills/a/SKILL.md": "a", "skills/é.md": "e", other: "" },
  });
  const to = join(root, "to");
  copyKnown(root, "skills", to);
  assert.deepEqual(filesIn(to), ["a/SKILL.md", "é.md"]);

  const never = join(root, "never");
  // git ignores the first one, so `git status` doesn't show it.
  for (const file of [".env", "SKILL.md~"]) writeFileSync(join(root, "skills/a", file), "");
  writeFileSync(join(root, "unknown elsewhere"), "");
  assert.throws(() => copyKnown(root, "skills", never), {
    message:
      "git doesn't know these files, and they would be copied along:\nskills/a/.env\nskills/a/SKILL.md~\nRemove them, or add them with `git add`.",
  });
  assert.ok(!existsSync(never));
});

test("neither the packed file nor the kit takes a file that git doesn't know", (t) => {
  const own = "packages/sonometer";
  const root = repositoryWith(t, {
    [`${own}/package.json`]: '{ "bundledDependencies": [] }',
    ...{ [`${own}/dist/a.js`]: "", [`${own}/wasm/a.js`]: "", [`${own}/skills/a.md`]: "" },
    [`${own}/types/adapter.d.ts`]: "",
    "fixtures/cold-agent/a.md": "",
  });
  writeFileSync(join(root, own, "skills/draft.md"), "");
  assert.throws(() => pack(root, join(root, "to")), /\npackages\/sonometer\/skills\/draft\.md\n/);
  writeFileSync(join(root, "fixtures/cold-agent/.env"), "");
  const folder = join(temporaryFolder(t), "kit");
  assert.throws(() => kit(root, folder), /\nfixtures\/cold-agent\/\.env\n/);
  assert.ok(!existsSync(folder));
  // This time the packing stops, when part of the kit is there already.
  rmSync(join(root, "fixtures/cold-agent/.env"));
  assert.throws(() => kit(root, folder), /\/skills\/draft\.md\n/);
  assert.ok(!existsSync(folder));
  mkdirSync(folder);
  assert.throws(() => kit(root, folder), /\/skills\/draft\.md\n/);
  assert.deepEqual(readdirSync(folder), []);
});

test("Rust's own notices, when they aren't installed, are asked for", (t) => {
  const folder = temporaryFolder(t);
  const docs = join(folder, "share/doc/rust");
  mkdirSync(join(docs, "licenses"), { recursive: true });
  const page = join(docs, "COPYRIGHT-library.html");
  for (const file of [join(docs, "licenses/MIT.txt"), page]) {
    assert.throws(
      () => rustNotices(folder),
      (/** @type {Error} */ { message }) => {
        return message.includes(`there is no ${file}. Install this toolchain again with rustup.`);
      },
    );
    writeFileSync(file, "text");
  }
  assert.deepEqual(rustNotices(folder), { mit: "text", page });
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
