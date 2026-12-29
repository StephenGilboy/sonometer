// Where a run keeps its records, and what git sees of it.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs, {
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  renameSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { syncBuiltinESMExports } from "node:module";
import { join } from "node:path";
import { type TestContext, test } from "node:test";
import { commitOf } from "../src/commit.ts";
import { readRepository } from "../src/reader.ts";
import { create, look, Store } from "../src/store.ts";
import { ADAPTER, repository } from "./fixtures.ts";
import { temporaryFolder } from "./repository.ts";
import { assertPlain } from "./terms.ts";

const RESULTS = ".sonometer/results";
const EVAL = "the-chat/planted-text";
const RUN = "20261228T190200Z-kqzm";

/** Git as nobody has set it up, so that no setting of whoever runs this counts. */
const ENV = {
  ...{ GIT_CONFIG_NOSYSTEM: "1", GIT_CONFIG_GLOBAL: "/dev/null" },
  ...{ GIT_AUTHOR_NAME: "A", GIT_AUTHOR_EMAIL: "a@example.com" },
  ...{ GIT_COMMITTER_NAME: "A", GIT_COMMITTER_EMAIL: "a@example.com" },
};

function git(root: string, ...args: string[]): string {
  const env = { ...process.env, ...ENV };
  const { status, stdout, stderr } = spawnSync("git", args, { cwd: root, encoding: "utf8", env });
  assert.equal(status, 0, stderr);
  return stdout;
}

function inGit(root: string): string {
  git(root, "init", "--quiet");
  git(root, "add", ".");
  git(root, "commit", "--quiet", "--message", "All");
  return root;
}

const where = (results = RESULTS) => ({ results, eval: EVAL });
const looked = (root: string, results = RESULTS) =>
  look(root, where(results), readRepository(root).root);

/** Every path below a folder, with what a file holds. */
function everything(root: string): string[] {
  const all = readdirSync(root, { recursive: true, withFileTypes: true });
  const line = (it: (typeof all)[number]) => {
    const path = join(it.parentPath, it.name);
    return it.isFile() ? `${path}\n${readFileSync(path, "utf8")}` : path;
  };
  return all.map(line).sort();
}

/** The sentence for what is in the way, and that nothing was written. */
function refused(root: string, results = RESULTS): string {
  const before = everything(root);
  const failure = looked(root, results);
  if (failure === undefined) assert.fail("nothing was in the way");
  assertPlain(failure.failed);
  assert.match(failure.failed, /\.$/);
  assert.deepEqual(everything(root), before);
  return failure.failed;
}

function made(root: string, run = RUN, results = RESULTS): Store {
  const store = create(root, where(results), run, "first\n");
  if (!(store instanceof Store)) assert.fail(JSON.stringify(store));
  return store;
}

test("each run has a folder of its own, and every line stays", (t) => {
  const root = repository(t);
  assert.equal(looked(root), undefined);
  assert.ok(!existsSync(join(root, RESULTS)));
  const store = made(root);
  assert.equal(store.folder, `${RESULTS}/${EVAL}/${RUN}`);
  const at = join(root, store.folder);
  store.add("second é\n");
  assert.equal(readFileSync(join(at, "run.jsonl"), "utf8"), "first\nsecond é\n");
  assert.equal(store.read().toString(), "first\nsecond é\n");
  store.report("{}\n");
  store.close();
  assert.deepEqual(readdirSync(at).sort(), ["report.json", "run.jsonl"]);
  assert.equal(readFileSync(join(at, "report.json"), "utf8"), "{}\n");
  assert.equal(readFileSync(join(root, RESULTS, ".gitignore"), "utf8"), "*\n");
  // Another run with the same name changes nothing.
  const before = everything(root);
  assert.equal(create(root, where(), RUN, "other\n"), "taken");
  assert.deepEqual(everything(root), before);
  assert.equal(made(root, "another").folder, `${RESULTS}/${EVAL}/another`);
});

test("a report that is there isn't replaced", (t) => {
  const root = repository(t);
  const store = made(root);
  const report = join(root, store.folder, "report.json");
  writeFileSync(report, "mine");
  assert.throws(() => store.report("{}\n"), /there is a report\.json already/);
  assert.equal(readFileSync(report, "utf8"), "mine");
});

test("what is in the way is told, and nothing is written", (t) => {
  const outside = temporaryFolder(t);
  const cases: [string, (root: string) => void, RegExp][] = [
    [
      RESULTS,
      (root) => symlinkSync(outside, join(root, RESULTS)),
      /^`\.sonometer\/results` is a link that leads outside this folder/,
    ],
    [
      RESULTS,
      (root) => writeFileSync(join(root, RESULTS), ""),
      /^`\.sonometer\/results` is not a folder/,
    ],
    [
      "runs",
      (root) => {
        mkdirSync(join(root, "runs"));
        writeFileSync(join(root, "runs/the-chat"), "");
      },
      /^`runs\/the-chat` is not a folder/,
    ],
    [
      "runs",
      (root) => {
        mkdirSync(join(root, "runs"));
        symlinkSync("../.gitignore", join(root, "runs/.gitignore"));
      },
      /^`runs\/\.gitignore` is a link, and git doesn't read a link of that name\./,
    ],
    [
      "runs",
      (root) => mkdirSync(join(root, "runs/.gitignore"), { recursive: true }),
      /^`runs\/\.gitignore` is not a file/,
    ],
  ];
  for (const [results, change, sentence] of cases) {
    const root = repository(t);
    change(root);
    assert.match(refused(root, results), sentence);
  }
});

test("a results folder never hides a definition, also not behind a link", (t) => {
  const hides = (path: string) =>
    new RegExp(`because git has to keep \`${path}\` and leave the results out`);
  // The results folder leads to the definitions, and the other way round.
  const one = repository(t);
  symlinkSync(".sonometer", join(one, "runs"));
  assert.match(refused(one, "runs"), hides(".sonometer"));
  const other = repository(t);
  mkdirSync(join(other, "runs"));
  renameSync(join(other, ".sonometer/projects"), join(other, "runs/projects"));
  symlinkSync("../runs/projects", join(other, ".sonometer/projects"));
  assert.match(refused(other, "runs"), hides(".sonometer/projects"));
  assert.match(refused(other, "runs/projects/deeper"), hides(".sonometer/projects"));
  const below = repository(t);
  symlinkSync(".sonometer/projects", join(below, "runs"));
  assert.match(refused(below, "runs/new"), hides(".sonometer/projects"));
  // A case file, and an adapter that is there.
  const cases = repository(t);
  symlinkSync("evals", join(cases, "runs"));
  assert.match(refused(cases, "runs"), hides("evals/cases.json"));
  const adapter = repository(t);
  mkdirSync(join(adapter, "runs"));
  rmSync(join(adapter, ADAPTER));
  writeFileSync(join(adapter, "runs/a.ts"), "");
  symlinkSync("../../runs/a.ts", join(adapter, ADAPTER));
  assert.match(refused(adapter, "runs"), hides(ADAPTER));
  // One that leads somewhere else is as good as any folder.
  const sound = repository(t);
  mkdirSync(join(sound, "elsewhere"));
  symlinkSync("elsewhere", join(sound, "runs"));
  assert.equal(looked(sound, "runs"), undefined);
  assert.equal(made(sound, RUN, "runs").folder, `runs/${EVAL}/${RUN}`);
  assert.ok(existsSync(join(sound, "elsewhere", EVAL, RUN, "run.jsonl")));
  // But not when a file that can't be read may name something in there.
  writeFileSync(join(sound, ".sonometer/projects/the-bot.toml"), "eval = ");
  assert.match(refused(sound, "runs"), /not every eval can be read in: `[^`]*the-bot\.toml`/);
  assert.equal(looked(sound), undefined);
});

test("a results folder hides no file that a run didn't write", (t) => {
  const other = (path: string) =>
    new RegExp(`because git leaves out everything in it, and \`${path}\` isn't from a run\\. Move`);
  // No definition names this one, or the one that does has a fault.
  for (const [file, told] of [
    ["cases.json", "bot/cases.json"],
    ["evals/cases.json", "bot/evals/cases.json"],
    ["a/b/c/cases.json", "bot/a/b/c/cases.json"],
    ["a/b/c/d/run.jsonl", "bot/a/b/c/d/run.jsonl"],
    ["a/b/run.jsonl", "bot/a/b/run.jsonl"],
    ["a/.gitignore", "bot/a/.gitignore"],
  ] as const) {
    const root = repository(t, { write: { [`bot/${file}`]: "" } });
    assert.match(refused(root, "bot"), other(told));
    // It stays so after a `.gitignore` as a run writes it.
    writeFileSync(join(root, "bot/.gitignore"), "*\n");
    assert.match(refused(root, "bot"), other(told));
    // Whoever wrote another one decides what git leaves out.
    writeFileSync(join(root, "bot/.gitignore"), "*.jsonl\n");
    assert.equal(looked(root, "bot"), undefined);
  }
  const linked = repository(t, { write: { "real/cases.json": "" } });
  symlinkSync("real", join(linked, "bot"));
  assert.match(refused(linked, "bot"), other("bot/cases.json"));
  const link = repository(t);
  mkdirSync(join(link, "bot"));
  symlinkSync("../evals/cases.json", join(link, "bot/cases.json"));
  assert.match(refused(link, "bot"), other("bot/cases.json"));
  // Nobody can say what is in a folder that can't be opened.
  const closed = repository(t);
  mkdirSync(join(closed, "bot/a"), { recursive: true });
  const locked =
    (real: Function) =>
    (path: unknown, ...rest: unknown[]) =>
      String(path).endsWith("bot/a") ? failing("EACCES") : real(path, ...rest);
  const failure = replacing(t, "readdirSync", locked, () => looked(closed, "bot"));
  assert.match(failure?.failed ?? "", other("bot/a"));
});

test("what runs and systems leave in a results folder stops no run", (t) => {
  const root = repository(t);
  const at = join(root, made(root).folder);
  writeFileSync(join(at, "notes.md"), "mine");
  writeFileSync(join(at, "report.json.part"), "");
  // The power went before the first record.
  mkdirSync(join(root, RESULTS, EVAL, "stopped"));
  mkdirSync(join(root, RESULTS, "another-chat/an-eval/without-a-run"), { recursive: true });
  for (const name of [".DS_Store", "the-chat/Thumbs.db", `${EVAL}/desktop.ini`]) {
    writeFileSync(join(root, RESULTS, name), "");
  }
  assert.equal(looked(root), undefined);
  made(root, "another");
  assert.equal(looked(root), undefined);
});

test("git sees nothing of a run, or a person is told", (t) => {
  // There is no `.gitignore` at the top.
  const root = inGit(repository(t));
  assert.equal(made(root).isSeenByGit, false);
  assert.equal(git(root, "status", "--porcelain", "--untracked-files=all"), "");
  // So it is in a folder of a repository.
  const above = temporaryFolder(t);
  const inner = join(above, "inner");
  renameSync(repository(t, { write: { [`${RESULTS}/.gitignore`]: "*.log\n" } }), inner);
  inGit(above);
  assert.equal(made(inner).isSeenByGit, true);
  // One that somebody wrote stays as it is, and may show the run.
  for (const [text, isSeen] of [
    ["*.log\n", true],
    ["*\n!*/\n!*.jsonl\n", true],
    // Git doesn't look into a folder that it ignores.
    ["*\n!*.jsonl\n", false],
    ["/the-chat/\n", false],
    ["*\n", false],
  ] as const) {
    const root = repository(t, { write: { [`${RESULTS}/.gitignore`]: text } });
    assert.equal(made(root, "outside").isSeenByGit, false);
    inGit(root);
    assert.equal(made(root).isSeenByGit, isSeen, text);
    assert.equal(readFileSync(join(root, RESULTS, ".gitignore"), "utf8"), text);
  }
});

test("without an answer of git, the file itself says it", (t) => {
  for (const [text, isSeen] of [
    ["*.log\n", true],
    ["*\r\n!*.jsonl\r\n", true],
    ["# all\r\n* \r\n", false],
  ] as const) {
    const root = inGit(repository(t, { write: { [`${RESULTS}/.gitignore`]: text } }));
    const store = withoutGit(t, () => made(root));
    assert.equal(store.isSeenByGit, isSeen, text);
  }
});

function withoutGit<T>(t: TestContext, run: () => T): T {
  const { PATH } = process.env;
  process.env.PATH = temporaryFolder(t);
  try {
    return run();
  } finally {
    process.env.PATH = PATH;
  }
}

/** Runs with one of Node's functions replaced. */
function replacing<T>(
  t: TestContext,
  name: "writeSync" | "fsyncSync" | "mkdirSync" | "openSync" | "readdirSync",
  replacement: (real: Function) => Function,
  run: () => T,
): T {
  const { mock } = t.mock.method(fs, name, replacement(fs[name] as Function) as never);
  syncBuiltinESMExports();
  try {
    return run();
  } finally {
    mock.restore();
    syncBuiltinESMExports();
  }
}

type Function = (...args: unknown[]) => unknown;

const failing = (code: string) => {
  throw Object.assign(new Error(`${code}: it can't be done`), { code });
};

test("each line is on the disk before the run goes on", (t) => {
  let flushed = 0;
  const counting = (real: Function) => (file: unknown) => {
    flushed += 1;
    return real(file);
  };
  replacing(t, "fsyncSync", counting, () => {
    const store = made(repository(t));
    assert.equal(flushed, 1);
    store.add("second\n");
    assert.equal(flushed, 2);
    store.report("{}\n");
    assert.equal(flushed, 3);
  });
  const store = made(repository(t));
  const full = () => () => failing("ENOSPC");
  assert.throws(() => replacing(t, "writeSync", full, () => store.add("x\n")), /ENOSPC/);
});

test("a folder that can't be made or used is told, and is no name that is taken", (t) => {
  const refusing =
    (end: string) =>
    (real: Function) =>
    (path: unknown, ...rest: unknown[]) =>
      String(path).endsWith(end) ? failing("EACCES") : real(path, ...rest);
  for (const [name, end] of [
    ["mkdirSync", RUN],
    ["openSync", "run.jsonl"],
  ] as const) {
    const root = repository(t);
    const run = () => create(root, where(), RUN, "first\n");
    const failure = replacing(t, name, refusing(end), run);
    assert.ok(typeof failure === "object" && "failed" in failure);
    assert.ok(failure.failed.includes(`${end}\` could not be written: EACCES`));
    assertPlain(failure.failed);
    assert.deepEqual(readdirSync(join(root, RESULTS, EVAL)), []);
  }
});

test("a disk that is full leaves no `.gitignore` that lets transcripts through", (t) => {
  const root = repository(t);
  const full = () => () => failing("ENOSPC");
  const failure = replacing(t, "writeSync", full, () => create(root, where(), RUN, "first\n"));
  assert.ok(typeof failure === "object" && "failed" in failure);
  assert.match(failure.failed, /^`\.sonometer\/results\/\.gitignore` could not be written/);
  assert.deepEqual(readdirSync(join(root, RESULTS)), []);
});

test("the commit is the one that is checked out", (t) => {
  const root = repository(t);
  assert.equal(commitOf(root), "not recorded");
  git(root, "init", "--quiet");
  // There is none yet.
  assert.equal(commitOf(root), "not recorded");
  inGit(root);
  const id = git(root, "rev-parse", "HEAD").trim();
  assert.deepEqual(commitOf(root), { recorded: { id, uncommitted: { recorded: false } } });
  writeFileSync(join(root, "new.txt"), "");
  assert.deepEqual(commitOf(root), { recorded: { id, uncommitted: { recorded: true } } });
  // It is the whole repository's, also from a folder in it.
  const inside = commitOf(join(root, ".sonometer"));
  assert.deepEqual(inside, { recorded: { id, uncommitted: { recorded: true } } });
  assert.equal(
    withoutGit(t, () => commitOf(root)),
    "not recorded",
  );
});

test("asking for the commit writes nothing", (t) => {
  const root = inGit(repository(t));
  const index = join(root, ".git/index");
  // Its time makes git look at every file, and want to write that down.
  fs.utimesSync(join(root, "evals/cases.json"), 1, 1);
  const before = readFileSync(index);
  assert.notEqual(commitOf(root), "not recorded");
  assert.deepEqual(readFileSync(index), before);
});
