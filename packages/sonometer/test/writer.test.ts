import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs, {
  appendFileSync,
  existsSync,
  mkdirSync,
  readFileSync,
  readlinkSync,
  renameSync,
  rmSync,
  statSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { syncBuiltinESMExports } from "node:module";
import { join } from "node:path";
import { type TestContext, test } from "node:test";
import { look, type Result, type Step, write } from "../src/writer.ts";
import { type Files, write as put, temporaryFolder } from "./repository.ts";
import { assertPlain } from "./terms.ts";

const FOLDER: Step = { path: ".sonometer/projects", folder: true };
const FILE: Step = { path: ".sonometer/a.toml", text: "a\nb\n" };
const DEEP: Step = { path: ".sonometer/skills/a/b/SKILL.md", text: "é\r\n" };
const LINE: Step = { path: "AGENTS.md", line: "read this" };
const IGNORED: Step = { path: ".gitignore", line: "/out/" };
const STEPS = [FOLDER, FILE, LINE, IGNORED];

/** The sentence of a step that failed, once it passes the terms test. */
function failed(result: Result): string {
  if (typeof result === "string" || !("failed" in result)) assert.fail(JSON.stringify(result));
  assertPlain(result.failed);
  assert.match(result.failed, /^`.*[.]$/);
  return result.failed;
}

const text = (root: string, path: string) => readFileSync(join(root, path), "utf8");

type Function = (...args: unknown[]) => unknown;

/** Replaces one of Node's functions while `run` runs. */
function replacing<T>(
  t: TestContext,
  name:
    | "writeSync"
    | "openSync"
    | "mkdirSync"
    | "unlinkSync"
    | "ftruncateSync"
    | "fstatSync"
    | "lstatSync",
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

/** Something happens just before the first call of a function goes ahead. */
const before =
  (happens: () => void) =>
  (real: Function): Function => {
    let isFirst = true;
    return (...args) => {
      if (isFirst) {
        isFirst = false;
        happens();
      }
      return real(...args);
    };
  };

const refused = (code: string) => Object.assign(new Error(`${code}: no\u001b`), { code });
const refuse = () => () => {
  throw refused("EACCES");
};

/** The disk is full after three bytes, and then `happens`. */
const full =
  (happens = () => {}) =>
  (real: Function): Function => {
    let isFirst = true;
    return (file, bytes) => {
      if (!isFirst) {
        happens();
        throw refused("ENOSPC");
      }
      isFirst = false;
      return real(file, bytes, 0, 3);
    };
  };

test("what is missing is written, and is there the next time", (t) => {
  const root = temporaryFolder(t);
  for (const step of [...STEPS, DEEP]) {
    assert.equal(look(root, step), "to_do");
    assert.equal(write(root, step), "written");
  }
  assert.ok(statSync(join(root, ".sonometer/projects")).isDirectory());
  assert.equal(text(root, ".sonometer/a.toml"), "a\nb\n");
  assert.equal(text(root, DEEP.path), "é\r\n");
  assert.equal(text(root, "AGENTS.md"), "read this\n");
  assert.equal(text(root, ".gitignore"), "/out/\n");
  for (const step of [...STEPS, DEEP]) {
    const refuseAll = () => replacing(t, "writeSync", refuse, () => write(root, step));
    assert.equal(look(root, step), "there");
    assert.equal(replacing(t, "mkdirSync", refuse, refuseAll), "there");
  }
});

test("looking changes nothing", (t) => {
  const root = temporaryFolder(t);
  for (const step of STEPS) look(root, step);
  assert.deepEqual(fs.readdirSync(root), []);
});

test("a file that is there is left as it is, and what differs is told", (t) => {
  const rows: [string | Buffer, Result][] = [
    ["a\nb\n", "there"],
    ["a\r\nb", "there"],
    [
      "a\nc\n",
      {
        differs: {
          only_there: [{ number: 2, text: "c" }],
          only_wanted: [{ number: 2, text: "b" }],
        },
      },
    ],
    ["a\n", { differs: { only_there: [], only_wanted: [{ number: 2, text: "b" }] } }],
    ["a\nb\nc\n", { differs: { only_there: [{ number: 3, text: "c" }], only_wanted: [] } }],
    ["", { differs: "empty" }],
    [Buffer.from([0x61, 0xe9]), { differs: "not_text" }],
  ];
  for (const [content, expected] of rows) {
    const root = temporaryFolder(t);
    put(root, { [FILE.path]: content });
    assert.deepEqual([look(root, FILE), write(root, FILE)], [expected, expected]);
    assert.deepEqual(readFileSync(join(root, FILE.path)), Buffer.from(content));
  }
  const root = temporaryFolder(t);
  put(root, { [FILE.path]: "" });
  assert.equal(look(root, { path: FILE.path, text: "" }), "there");
});

test("a line goes to the end, and every byte before it stays", (t) => {
  const latin = (end: string) => Buffer.from(`caf\u00e9\n${end}`, "latin1");
  const rows: [string | Buffer, string | undefined][] = [
    ["", "read this\n"],
    ["a\n", "read this\n"],
    ["a", "\nread this\n"],
    ["a\r\nb", "\r\nread this\r\n"],
    ["\ufeffa\n", "read this\n"],
    ["a\nread this\nb", undefined],
    ["\ufeffread this\n", undefined],
    [latin("read this\n"), undefined],
  ];
  for (const [content, added] of rows) {
    const root = temporaryFolder(t);
    put(root, { [LINE.path]: content });
    assert.equal(write(root, LINE), added === undefined ? "there" : "written");
    const whole = Buffer.concat([Buffer.from(content), Buffer.from(added ?? "")]);
    assert.deepEqual(readFileSync(join(root, LINE.path)), whole);
  }
  const root = temporaryFolder(t);
  put(root, { [LINE.path]: latin("a") });
  assert.equal(
    failed(write(root, LINE)),
    "`AGENTS.md` isn't UTF-8 text, so nothing was added to it. Add this line yourself: `read this`.",
  );
  assert.deepEqual(readFileSync(join(root, LINE.path)), latin("a"));
});

/** The path a link stands at, and the steps that it is in the way of. */
const LINKS: [string, Step[], "folder" | "file"][] = [
  [".sonometer", [FOLDER, FILE, DEEP], "folder"],
  [".sonometer/projects", [FOLDER], "folder"],
  [FILE.path, [FILE], "file"],
  [LINE.path, [LINE], "file"],
];

function linked(root: string, path: string, target: string) {
  if (path.includes("/")) mkdirSync(join(root, ".sonometer"));
  symlinkSync(target, join(root, path));
}

test("nothing is written through a link that leads outside, or nowhere", (t) => {
  for (const [path, steps, kind] of LINKS) {
    const outside = temporaryFolder(t);
    put(outside, { "folder/a": "a", file: "theirs\n" });
    const inside = temporaryFolder(t);
    for (const [target, why] of [
      [
        join(outside, kind),
        "is a link that leads outside this folder, so nothing was written there. ",
      ],
      [join(outside, "gone"), "can't be opened, so nothing was compared or written there. "],
      [join(inside, "gone"), "can't be opened, so nothing was compared or written there. "],
    ] as const) {
      const root = temporaryFolder(t);
      linked(root, path, target);
      for (const step of steps) {
        assert.ok(failed(write(root, step)).startsWith(`\`${path}\` ${why}`));
        assert.deepEqual(look(root, step), write(root, step));
      }
      assert.equal(readlinkSync(join(root, path)), target);
    }
    assert.deepEqual(fs.readdirSync(outside).sort(), ["file", "folder"]);
    assert.deepEqual(fs.readdirSync(join(outside, "folder")), ["a"]);
    assert.equal(text(outside, "file"), "theirs\n");
    assert.deepEqual(fs.readdirSync(inside), []);
  }
});

test("a link that leads inside is followed", (t) => {
  for (const [path, steps, kind] of LINKS) {
    const root = temporaryFolder(t);
    put(root, {
      "real/folder/x": "",
      "real/file": kind === "file" && path === FILE.path ? "a\nb\n" : "ours\n",
    });
    linked(root, path, join(root, "real", kind));
    for (const step of steps) {
      assert.equal(
        write(root, step),
        path === FILE.path || (step.path === path && kind === "folder") ? "there" : "written",
      );
      assert.equal(look(root, step), "there");
    }
    if (path === LINE.path) assert.equal(text(root, "real/file"), "ours\nread this\n");
    if (path === ".sonometer") assert.equal(text(root, "real/folder/a.toml"), "a\nb\n");
  }
});

test("a .gitignore that is a link is left, because git doesn't read it", (t) => {
  for (const content of ["", "/out/\n"]) {
    const root = temporaryFolder(t);
    put(root, { real: content });
    symlinkSync("real", join(root, ".gitignore"));
    assert.equal(
      failed(write(root, IGNORED)),
      "`.gitignore` is a link, and git doesn't read a link of that name. Put a file there that holds this line: `/out/`.",
    );
    assert.equal(text(root, "real"), content);
  }
});

test("something of the wrong kind is left where it is", { timeout: 20_000 }, (t) => {
  const pipe = (root: string, path: string) =>
    assert.equal(spawnSync("mkfifo", [join(root, path)]).status, 0);
  const rows: [Files, Step, string, string][] = [
    [{ ".sonometer": "" }, FILE, ".sonometer", "folder"],
    [{ ".sonometer": "" }, FOLDER, ".sonometer", "folder"],
    [{ ".sonometer": "" }, DEEP, ".sonometer", "folder"],
    [{ ".sonometer/skills/a": "" }, DEEP, ".sonometer/skills/a", "folder"],
    [{ ".sonometer/projects": "" }, FOLDER, FOLDER.path, "folder"],
    [{ [`${FILE.path}/x`]: "" }, FILE, FILE.path, "file"],
    [{ "AGENTS.md/x": "" }, LINE, LINE.path, "file"],
    [{ ".gitignore/x": "" }, IGNORED, IGNORED.path, "file"],
  ];
  const said = {
    folder: "is not a folder, so nothing was written in it. Move it out of the way.",
    file: "is not a file, so nothing was compared or written there. Move it out of the way.",
  };
  for (const [files, step, path, kind] of rows) {
    const root = temporaryFolder(t);
    put(root, files);
    assert.equal(failed(write(root, step)), `\`${path}\` ${said[kind as "folder"]}`);
  }
  for (const [step, kind] of [
    [FOLDER, "folder"],
    [FILE, "file"],
    [LINE, "file"],
  ] as const) {
    const root = temporaryFolder(t);
    mkdirSync(join(root, ".sonometer"));
    pipe(root, step.path);
    assert.equal(failed(write(root, step)), `\`${step.path}\` ${said[kind]}`);
  }
});

test("what the system refuses is named with the reason, and the next run does it", (t) => {
  for (const [name, step, path] of [
    ["mkdirSync", FOLDER, ".sonometer"],
    ["mkdirSync", FILE, ".sonometer"],
    ["openSync", FILE, FILE.path],
    ["openSync", LINE, LINE.path],
  ] as const) {
    const root = temporaryFolder(t);
    const result = replacing(t, name, refuse, () => write(root, step));
    assert.equal(failed(result), `\`${path}\` could not be written: EACCES: no\\u{1b}.`);
    assert.equal(write(root, step), "written");
  }
  // A file that may not be read can't be compared. Reading opens it too.
  const root = temporaryFolder(t);
  put(root, { [LINE.path]: "a\n", [FILE.path]: "a\nb\n" });
  for (const step of [LINE, FILE]) {
    const result = replacing(t, "openSync", refuse, () => write(root, step));
    assert.ok(
      failed(result).startsWith(`\`${step.path}\` can't be opened, so nothing was compared`),
    );
  }
  assert.equal(text(root, LINE.path), "a\n");
});

test("a write that stops halfway leaves no part behind", (t) => {
  const root = temporaryFolder(t);
  for (const step of [FILE, LINE]) {
    const result = replacing(t, "writeSync", full(), () => write(root, step));
    assert.equal(failed(result), `\`${step.path}\` could not be written: ENOSPC: no\\u{1b}.`);
    assert.equal(existsSync(join(root, step.path)), false);
  }
  put(root, { [LINE.path]: "ours" });
  const result = replacing(t, "writeSync", full(), () => write(root, LINE));
  assert.equal(failed(result), "`AGENTS.md` could not be written: ENOSPC: no\\u{1b}.");
  assert.equal(text(root, LINE.path), "ours");
  assert.equal(write(root, LINE), "written");
  assert.equal(text(root, LINE.path), "ours\nread this\n");
});

test("a write that takes several goes is finished", (t) => {
  const inThrees =
    (real: Function): Function =>
    (file, bytes, from) =>
      real(file, bytes, from, Math.min(3, (bytes as Buffer).length - Number(from)));
  const root = temporaryFolder(t);
  assert.equal(
    replacing(t, "writeSync", inThrees, () => write(root, LINE)),
    "written",
  );
  assert.equal(text(root, LINE.path), "read this\n");
});

test("a part that can't be taken back is named", (t) => {
  const root = temporaryFolder(t);
  const twice = (name: "unlinkSync" | "ftruncateSync", step: Step) =>
    failed(
      replacing(t, name, refuse, () => replacing(t, "writeSync", full(), () => write(root, step))),
    );
  assert.match(
    twice("unlinkSync", FILE),
    / What is there now may be a part of it\. Look at it, and delete it if so\.$/,
  );
  put(root, { [LINE.path]: "ours\n" });
  assert.match(twice("ftruncateSync", LINE), / A part of the line may be in it\.$/);
});

test("text that somebody else adds in the meantime is never lost", (t) => {
  const theirs = "# Our rules\n";
  // A new file: they add to it before it is filled, and after a part of it.
  for (const [step, whole] of [
    [LINE, `${theirs}read this\n`],
    [FILE, `${theirs}a\nb\n`],
  ] as const) {
    const root = temporaryFolder(t);
    const adds = () => appendFileSync(join(root, step.path), theirs);
    const result = replacing(t, "writeSync", before(adds), () => write(root, step));
    assert.equal(text(root, step.path), whole);
    if (step === LINE) assert.equal(result, "written");
    else {
      assert.equal(
        failed(result),
        "`.sonometer/a.toml` changed while `sonometer init` was writing, so look at what is there.",
      );
    }
  }
  const root = temporaryFolder(t);
  const path = join(root, LINE.path);
  const adds = () => fs.appendFileSync(path, theirs);
  const again = () => replacing(t, "writeSync", full(adds), () => write(root, LINE));
  assert.match(failed(again()), /What is there now may be a part of it/);
  assert.equal(text(root, LINE.path), `rea${theirs}`);
  // A file that is there: before the read, before the append and after a part of it.
  writeFileSync(path, "ours\n");
  assert.equal(
    replacing(
      t,
      "openSync",
      before(() => {}),
      () => look(root, LINE),
    ),
    "to_do",
  );
  assert.equal(
    replacing(t, "writeSync", before(adds), () => write(root, LINE)),
    "written",
  );
  assert.equal(text(root, LINE.path), `ours\n${theirs}read this\n`);
  writeFileSync(path, "ours\n");
  assert.match(failed(again()), / A part of the line may be in it\.$/);
  assert.equal(text(root, LINE.path), `ours\nrea${theirs}`);
});

test("nothing is said of a part when none was written", (t) => {
  const root = temporaryFolder(t);
  put(root, { [LINE.path]: "ours\n" });
  const grows = () => () => {
    appendFileSync(join(root, LINE.path), "theirs\n");
    throw refused("ENOSPC");
  };
  const result = replacing(t, "writeSync", grows, () => write(root, LINE));
  assert.equal(failed(result), "`AGENTS.md` could not be written: ENOSPC: no\\u{1b}.");
  assert.equal(text(root, LINE.path), "ours\ntheirs\n");
});

test("a file on another disk is not ours, whatever its number", (t) => {
  const root = temporaryFolder(t);
  const elsewhere =
    (real: Function): Function =>
    (...args) => {
      const stats = real(...args) as fs.BigIntStats;
      return Object.assign(stats, { dev: stats.dev + 1n });
    };
  const result = replacing(t, "fstatSync", elsewhere, () =>
    replacing(t, "writeSync", full(), () => write(root, LINE)),
  );
  assert.match(failed(result), /What is there now may be a part of it/);
  assert.equal(text(root, LINE.path), "rea");
});

test("a folder that isn't there once it is made is not written in", (t) => {
  const outside = temporaryFolder(t);
  const root = temporaryFolder(t);
  assert.equal(
    failed(
      replacing(
        t,
        "mkdirSync",
        () => () => {},
        () => write(root, FILE),
      ),
    ),
    "`.sonometer` changed while `sonometer init` was writing, so look at what is there.",
  );
  const links = () => symlinkSync(outside, join(root, ".sonometer"));
  const result = replacing(t, "mkdirSync", before(links), () => write(root, FILE));
  assert.match(failed(result), /^`\.sonometer` is a link that leads outside this folder/);
  assert.deepEqual(fs.readdirSync(outside), []);
  assert.deepEqual(fs.readdirSync(root), [".sonometer"]);
});

test("a file that somebody else puts in place of ours is not removed", (t) => {
  const root = temporaryFolder(t);
  const path = join(root, LINE.path);
  const replaces = () => {
    writeFileSync(join(root, "new"), "abc");
    renameSync(join(root, "new"), path);
  };
  const result = replacing(t, "writeSync", full(replaces), () => write(root, LINE));
  assert.match(failed(result), /What is there now may be a part of it/);
  assert.equal(text(root, LINE.path), "abc");
});

test("two files whose long numbers are one apart are not the same", (t) => {
  // The first number that an ordinary number can't tell from the next.
  const first = 2n ** 53n;
  const numbered =
    (ino: bigint) =>
    (real: Function): Function =>
    (...args) => {
      const stats = real(...args) as fs.Stats | fs.BigIntStats;
      return Object.assign(stats, { ino: typeof stats.ino === "bigint" ? ino : Number(ino) });
    };
  const stopped = (ino: bigint) => {
    const root = temporaryFolder(t);
    const result = replacing(t, "lstatSync", numbered(ino), () =>
      replacing(t, "fstatSync", numbered(first), () =>
        replacing(t, "writeSync", full(), () => write(root, LINE)),
      ),
    );
    failed(result);
    return existsSync(join(root, LINE.path));
  };
  assert.equal(stopped(first + 1n), true);
  assert.equal(stopped(first), false);
});

test("a folder that may not be entered gets a sentence for every step", (t) => {
  const root = temporaryFolder(t);
  for (const step of [LINE, IGNORED]) {
    const result = replacing(t, "lstatSync", refuse, () => write(root, step));
    assert.ok(failed(result).startsWith(`\`${step.path}\` can't be opened`));
  }
});

test("a path can't garble the terminal", (t) => {
  const root = temporaryFolder(t);
  const step: Step = { path: "a\u001b/b", text: "a" };
  put(root, { "a\u001b": "" });
  assert.match(failed(write(root, step)), /^`a\\u\{1b\}` is not a folder/);
  rmSync(join(root, "a\u001b"));
  const result = replacing(t, "openSync", refuse, () => write(root, step));
  assert.match(failed(result), /^`a\\u\{1b\}\/b` could not be written/);
});

test("what somebody else made and removed again gets a sentence", (t) => {
  for (const step of [FILE, LINE]) {
    const root = temporaryFolder(t);
    const wasThere = () => () => {
      throw refused("EEXIST");
    };
    const result = replacing(t, "openSync", wasThere, () => write(root, step));
    assert.match(failed(result), / changed while `sonometer init` was writing, so look /);
  }
});

test("a link that appears just before a line is added is not followed", (t) => {
  const root = temporaryFolder(t);
  const outside = join(temporaryFolder(t), "file");
  writeFileSync(outside, "theirs\n");
  put(root, { [LINE.path]: "ours\n" });
  const links = () => {
    rmSync(join(root, LINE.path));
    symlinkSync(outside, join(root, LINE.path));
  };
  // The first opening is the one that looks.
  const result = replacing(t, "openSync", before(links), () => write(root, LINE));
  assert.match(failed(result), /^`AGENTS\.md` is a link that leads outside this folder/);
  assert.equal(readFileSync(outside, "utf8"), "theirs\n");
});

test("what somebody else makes in the meantime is theirs", (t) => {
  const making = (step: Step, name: "openSync" | "mkdirSync", content: string) => {
    const root = temporaryFolder(t);
    mkdirSync(join(root, ".sonometer"));
    const makes = () => {
      if ("folder" in step) spawnSync("mkdir", [join(root, step.path)]);
      else spawnSync("sh", ["-c", 'printf "$1" > "$2"', "sh", content, join(root, step.path)]);
    };
    const result = replacing(t, name, before(makes), () => write(root, step));
    return [result, "folder" in step ? undefined : text(root, step.path)];
  };
  assert.deepEqual(making(FOLDER, "mkdirSync", ""), ["written", undefined]);
  assert.deepEqual(making(FILE, "openSync", "a\nb\n"), ["there", "a\nb\n"]);
  const [differs, kept] = making(FILE, "openSync", "theirs\n");
  assert.ok(typeof differs === "object" && "differs" in differs);
  assert.equal(kept, "theirs\n");
  assert.deepEqual(making(LINE, "openSync", "read this\n"), ["there", "read this\n"]);
});

/** Runs a step on a file that holds this, while something happens before it is opened to append. */
function meanwhile(
  t: TestContext,
  happens: (path: string) => void,
  name: "openSync" | "writeSync",
) {
  const root = temporaryFolder(t);
  const path = join(root, LINE.path);
  put(root, { [LINE.path]: "ours\n" });
  // Looking opens the file too, and that isn't the opening meant here.
  let isAppending = name === "writeSync";
  const result = replacing(
    t,
    name,
    (real) =>
      (...args) => {
        if (args[1] !== "r" && (name === "writeSync" || typeof args[1] === "number"))
          isAppending = true;
        if (isAppending) happens(path);
        isAppending = false;
        return real(...args);
      },
    () => write(root, LINE),
  );
  return {
    result,
    now: statSync(path, { throwIfNoEntry: false })?.isFile() ? text(root, LINE.path) : undefined,
  };
}

test("a line that isn't there on its own afterwards is not reported as written", (t) => {
  const said =
    "`AGENTS.md` changed while `sonometer init` was writing, so look whether this line is there on its own: `read this`.";
  const stuck = meanwhile(t, (path) => appendFileSync(path, "theirs"), "writeSync");
  assert.equal(stuck.now, "ours\ntheirsread this\n");
  assert.equal(failed(stuck.result), said);
  const saved = meanwhile(
    t,
    (path) => {
      writeFileSync(`${path}.new`, "edited\n");
      renameSync(`${path}.new`, path);
    },
    "writeSync",
  );
  assert.equal(saved.now, "edited\n");
  assert.equal(failed(saved.result), said);
  const folder = meanwhile(
    t,
    (path) => {
      rmSync(path);
      mkdirSync(path);
    },
    "writeSync",
  );
  assert.match(failed(folder.result), /^`AGENTS\.md` is not a file/);
});

test("the file is read again when it is opened to append", (t) => {
  const added = meanwhile(t, (path) => appendFileSync(path, "read this\n"), "openSync");
  assert.deepEqual(added, { result: "there", now: "ours\nread this\n" });
  const gone = meanwhile(t, (path) => rmSync(path), "openSync");
  assert.match(failed(gone.result), /^`AGENTS\.md` could not be written: ENOENT/);
  assert.equal(gone.now, undefined);
  const outside = join(temporaryFolder(t), "file");
  writeFileSync(outside, "theirs\n");
  const link = meanwhile(
    t,
    (path) => {
      rmSync(path);
      symlinkSync(outside, path);
    },
    "openSync",
  );
  const pipe = meanwhile(
    t,
    (path) => spawnSync("sh", ["-c", 'rm "$1" && mkfifo "$1"', "sh", path]),
    "openSync",
  );
  assert.match(failed(pipe.result), /^`AGENTS\.md` is not a file/);
  assert.match(failed(link.result), /^`AGENTS\.md` could not be written: ELOOP/);
  assert.equal(readFileSync(outside, "utf8"), "theirs\n");
});
