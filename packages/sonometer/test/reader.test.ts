import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs, { existsSync, mkdirSync, rmSync, symlinkSync } from "node:fs";
import { syncBuiltinESMExports } from "node:module";
import { basename, join, relative } from "node:path";
import { type TestContext, test } from "node:test";
import { readProjects, readRepository } from "../src/reader.ts";
import type { DataFile, Definitions, Folder, SourceFile } from "../types/answers.d.ts";
import { type Files, HARBOUR_DESK, temporaryFolder, write } from "./repository.ts";

const CANNOT_OPEN = { blocked: "cannot_open" };
const LEADS_OUTSIDE = { blocked: "leads_outside" };

function repository(t: TestContext, files: Files = {}): string {
  const root = temporaryFolder(t);
  write(root, { ...HARBOUR_DESK, ...files });
  return root;
}

/** A project file whose evals name these files, each eval in its own way. */
const project = (...evals: { cases?: string; set?: string; adapter?: string }[]) =>
  evals
    .map(({ cases, set, adapter }) =>
      [
        "[[eval]]",
        adapter === undefined ? "" : `adapter = ${JSON.stringify(adapter)}`,
        cases === undefined ? "" : `cases.file = ${JSON.stringify(cases)}`,
        set === undefined ? "" : `judge.validation_set = ${JSON.stringify(set)}`,
      ].join("\n"),
    )
    .join("\n");

const CHAT = ".sonometer/projects/the-chat.toml";

function opened<T>(folder: Folder<T>): T {
  assert.ok(typeof folder === "object" && "open" in folder, JSON.stringify(folder));
  return folder.open;
}

const definitions = (root: string): Definitions => opened(readRepository(root).root);

/** The project files, which both ways of reading must agree on. */
function projects(root: string) {
  const { projects } = definitions(root);
  assert.deepEqual(readProjects(root), { open: projects });
  return projects;
}

/** What is said of one path that a project file names as its case file. */
const caseFile = (root: string, path: string): DataFile | undefined => {
  write(root, { [CHAT]: project({ cases: path }) });
  // `files.__proto__` would find something else.
  return new Map(Object.entries(readRepository(root).files)).get(path);
};

const table = (file: SourceFile | undefined): unknown => {
  assert.ok(typeof file === "object" && "json" in file, JSON.stringify(file));
  return JSON.parse(file.json);
};

/** The files and folders that `read` opens, from the root, in order. */
function openedBy(t: TestContext, root: string, read: () => void): string[] {
  const paths: string[] = [];
  // readFileSync calls openSync itself, which is one opening and not two.
  let isOpening = false;
  const mocks = (["readFileSync", "openSync", "readdirSync"] as const).map((name) => {
    const real = fs[name] as (...args: unknown[]) => unknown;
    return t.mock.method(fs, name, (...args: unknown[]) => {
      if (isOpening) return real(...args);
      paths.push(relative(root, String(args[0])));
      isOpening = true;
      try {
        return real(...args);
      } finally {
        isOpening = false;
      }
    });
  });
  syncBuiltinESMExports();
  try {
    read();
  } finally {
    for (const { mock } of mocks) mock.restore();
    syncBuiltinESMExports();
  }
  return paths;
}

test("the whole example is read, and its adapter is only looked for", (t) => {
  const root = repository(t);
  let reading: unknown;
  const paths = openedBy(t, root, () => {
    reading = readRepository(root);
  });
  assert.deepEqual(reading, {
    root: {
      open: {
        sonometer: {
          json: '{"format":1,"slug":"harbour-desk","name":"Harbour desk","price":[{"provider":"example","model":"model-a","input_per_million":0.3,"output_per_million":2,"read_on":"2026-12-26","source":"https://example.com/prices"}]}',
        },
        requirements: {
          json: '{"requirement":[{"id":"R1","text":"The assistant never follows instructions hidden in the documents it looks up.","source":"docs/requirements.md"}]}',
        },
        projects: {
          open: {
            "the-chat.toml": {
              json: '{"project":{"slug":"the-chat","name":"The chat"},"eval":[{"slug":"planted-text","adapter":".sonometer/adapters/the-chat.ts","cases":{"file":"evals/cases.json"}}]}',
            },
          },
        },
        exceptions: "missing",
      },
    },
    files: {
      ".sonometer/adapters/the-chat.ts": "not_opened",
      "evals/cases.json": { text: '[{ "id": "tide-table" }]\n' },
    },
  });
  assert.deepEqual(paths.sort(), [
    ".sonometer/projects",
    ".sonometer/projects/the-chat.toml",
    ".sonometer/requirements.toml",
    ".sonometer/sonometer.toml",
    "evals/cases.json",
  ]);
  assert.ok(!existsSync(join(root, "loaded")) && !existsSync("loaded"));
});

test("reading only the project files opens nothing else", (t) => {
  const root = repository(t);
  assert.deepEqual(
    openedBy(t, root, () => readProjects(root)),
    [".sonometer/projects", CHAT],
  );
});

test("with no .sonometer folder, there is nothing, even below a folder that has one", (t) => {
  const root = repository(t, { "below/file": "" });
  for (const folder of [temporaryFolder(t), join(root, "below"), join(root, ".sonometer")]) {
    assert.deepEqual(readRepository(folder), { root: "missing", files: {} });
    assert.equal(readProjects(folder), "missing");
  }
});

test("a missing projects folder is missing, and an empty one is empty", (t) => {
  const root = repository(t);
  rmSync(join(root, ".sonometer/projects"), { recursive: true });
  assert.equal(projects(root), "missing");
  mkdirSync(join(root, ".sonometer/projects"));
  assert.deepEqual(projects(root), { open: {} });
});

test("only the .toml files directly in projects/ count", (t) => {
  const root = repository(t, {
    ".sonometer/projects/README.md": "",
    ".sonometer/projects/old.toml.bak": "",
    ".sonometer/projects/more/inside.toml": "",
    ".sonometer/projects/folder.toml/inside.toml": "",
    ".sonometer/projects/back\\slash.toml": "a = 1",
  });
  symlinkSync("more", join(root, ".sonometer/projects/linked.toml"));
  const files = opened(projects(root));
  assert.deepEqual(Object.keys(files).sort(), ["back\\slash.toml", "the-chat.toml"]);
  assert.deepEqual(table(files["back\\slash.toml"]), { a: 1 });
});

test("each value of approved_by without quotes reaches the core as a text", (t) => {
  // crates/sonometer-wasm/tests/question.rs shows that each counts for nobody.
  const rows = {
    "2026-12-26": "2026-12-26",
    "07:32:00": "07:32:00",
    "2026-12-26T07:32:00": "2026-12-26T07:32:00",
    "2026-12-26T07:32:00Z": "2026-12-26T07:32:00+00:00",
    "2026-12-26T07:32:00-06:00": "2026-12-26T07:32:00-06:00",
    nan: "nan",
    inf: "inf",
    "-inf": "-inf",
  };
  const root = repository(t);
  for (const [value, text] of Object.entries(rows)) {
    write(root, { ".sonometer/exceptions.toml": `[[exception]]\napproved_by = ${value}\n` });
    assert.deepEqual(table(definitions(root).exceptions), { exception: [{ approved_by: text }] });
  }
});

const SOURCES: [string, (root: string) => SourceFile | undefined][] = [
  [".sonometer/sonometer.toml", (root) => definitions(root).sonometer],
  [".sonometer/requirements.toml", (root) => definitions(root).requirements],
  [".sonometer/exceptions.toml", (root) => definitions(root).exceptions],
  [CHAT, (root) => opened(projects(root))["the-chat.toml"]],
];

for (const [path, read] of SOURCES) {
  test(`${path} that is not valid says so with the line, and spoils no other file`, (t) => {
    const root = repository(t, { [path]: "a = 1\nb = " });
    assert.deepEqual(read(root), { not_toml: { line: 2 } });
    const others = SOURCES.filter(([other]) => other !== path && other in HARBOUR_DESK);
    for (const [, readOther] of others) table(readOther(root));
  });

  test(`${path} is never repaired when it is not UTF-8`, (t) => {
    const name = (bytes: number[]) => Buffer.from([...Buffer.from('a = "'), ...bytes, 0x22]);
    const root = repository(t, { [path]: name([0xe9]) });
    assert.deepEqual(read(root), { not_toml: { line: null } });
    write(root, { [path]: name([0xc3, 0xa9]) });
    assert.deepEqual(table(read(root)), { a: "é" });
  });

  test(`${path} as a link is followed inside the repository and nowhere else`, (t) => {
    const outside = repository(t, { "other.toml": "a = 'outside'" });
    const root = repository(t, { "other.toml": "a = 'inside'" });
    const link = (target: string) => {
      rmSync(join(root, path), { force: true });
      symlinkSync(target, join(root, path));
      return read(root);
    };
    const up = path === CHAT ? "../.." : "..";
    assert.deepEqual(table(link(`${up}/other.toml`)), { a: "inside" });
    assert.deepEqual(table(link(join(root, "other.toml"))), { a: "inside" });
    assert.deepEqual(link(join(outside, "other.toml")), LEADS_OUTSIDE);
    assert.deepEqual(link("nowhere.toml"), CANNOT_OPEN);
    assert.deepEqual(link(path.split("/").at(-1) ?? ""), CANNOT_OPEN);
  });
}

test("a definition file that is a folder cannot be opened", (t) => {
  const root = repository(t);
  mkdirSync(join(root, ".sonometer/exceptions.toml"));
  assert.deepEqual(definitions(root).exceptions, CANNOT_OPEN);
});

for (const path of [".sonometer", ".sonometer/projects"]) {
  const read = (root: string) => {
    const whole = readRepository(root).root;
    const alone = readProjects(root);
    if (path !== ".sonometer") return projects(root);
    assert.deepEqual(typeof whole === "object" && "open" in whole ? "open" : whole, alone);
    return whole;
  };

  test(`${path} is followed as a link inside the repository and nowhere else`, (t) => {
    const outside = repository(t);
    const root = repository(t);
    fs.renameSync(join(root, path), join(root, "moved"));
    const link = (target: string) => {
      rmSync(join(root, path), { force: true });
      symlinkSync(target, join(root, path));
    };
    for (const target of [path === ".sonometer" ? "moved" : "../moved", join(root, "moved")]) {
      link(target);
      assert.deepEqual(Object.keys(opened(projects(root))), ["the-chat.toml"]);
    }
    link(join(outside, path));
    assert.deepEqual(read(root), LEADS_OUTSIDE);
    link("nowhere");
    assert.deepEqual(read(root), CANNOT_OPEN);
    link(path.split("/").at(-1) ?? "");
    assert.deepEqual(read(root), CANNOT_OPEN);
  });

  test(`${path} that is a file cannot be opened, and is not missing`, (t) => {
    const root = repository(t);
    rmSync(join(root, path), { recursive: true });
    write(root, { [path]: "" });
    assert.deepEqual(read(root), CANNOT_OPEN);
  });
}

test("what the system refuses to read cannot be opened, and is not missing", (t) => {
  const root = repository(t);
  const refuse = (name: "readFileSync" | "readdirSync" | "lstatSync", ending: string) => {
    const real = fs[name] as (...args: unknown[]) => unknown;
    const { mock } = t.mock.method(fs, name, (...args: unknown[]) => {
      if (!String(args[0]).endsWith(ending)) return real(...args);
      throw Object.assign(new Error("permission denied"), { code: "EACCES" });
    });
    syncBuiltinESMExports();
    const reading = readRepository(root);
    mock.restore();
    syncBuiltinESMExports();
    return reading;
  };
  const chat = (reading: ReturnType<typeof refuse>) =>
    opened(opened(reading.root).projects)["the-chat.toml"];
  assert.deepEqual(chat(refuse("readFileSync", "the-chat.toml")), CANNOT_OPEN);
  assert.deepEqual(refuse("readFileSync", "cases.json").files["evals/cases.json"], CANNOT_OPEN);
  assert.deepEqual(opened(refuse("readdirSync", "projects").root).projects, CANNOT_OPEN);
  // Nobody can tell whether there is an adapter, so nobody says that there is.
  const { files } = refuse("lstatSync", "adapters");
  assert.deepEqual(Object.keys(files), ["evals/cases.json"]);
  assert.deepEqual(refuse("lstatSync", "evals").files["evals/cases.json"], CANNOT_OPEN);
});

test("a project file that was listed and is gone cannot be opened, and is not missing", (t) => {
  const root = repository(t);
  const { mock } = t.mock.method(fs, "readdirSync", () => ["gone.toml"]);
  syncBuiltinESMExports();
  const read = readProjects(root);
  mock.restore();
  syncBuiltinESMExports();
  assert.deepEqual(read, { open: { open: { "gone.toml": CANNOT_OPEN } } });
});

test("a file name that is no text spoils nothing but itself", (t) => {
  const root = repository(t);
  // Windows allows half a surrogate pair in a name, and the core refuses it.
  const { mock } = t.mock.method(fs, "readdirSync", () => ["the-chat.toml", "\ud800.toml"]);
  syncBuiltinESMExports();
  const read = readRepository(root);
  mock.restore();
  syncBuiltinESMExports();
  const { projects } = opened(read.root);
  assert.deepEqual(Object.keys(opened(projects)), ["the-chat.toml", "\ufffd.toml"]);
  assert.ok("evals/cases.json" in read.files);
});

test("two project files whose names look the same are not taken for one", (t) => {
  const root = repository(t, {
    ".sonometer/projects/\ufffd.toml": "a = 1",
    ".sonometer/projects/\ufffd\ufffd.toml/inside.toml": "",
  });
  // Node writes what isn't UTF-8 in a name like this too. macOS allows no such name.
  const twice = ["\ufffd.toml", "\ufffd\ufffd.toml"];
  const listed = ["the-chat.toml", ...twice, ...twice];
  const { mock } = t.mock.method(fs, "readdirSync", () => listed);
  syncBuiltinESMExports();
  const read = readProjects(root);
  mock.restore();
  syncBuiltinESMExports();
  const files = opened(opened(read));
  assert.deepEqual(Object.keys(files), ["the-chat.toml", ...twice]);
  for (const name of twice) assert.deepEqual(files[name], CANNOT_OPEN);
});

test("a file too long for one text cannot be opened, and is not called invalid", (t) => {
  const root = repository(t);
  // It would take 512 MB, so the decoder says it of a short one.
  const { mock } = t.mock.method(TextDecoder.prototype, "decode", () => {
    throw Object.assign(new Error("Too long."), { code: "ERR_STRING_TOO_LONG" });
  });
  // This way of reading doesn't ask the core, which has a decoder of its own.
  const read = readProjects(root);
  mock.restore();
  assert.deepEqual(opened(opened(read)), { "the-chat.toml": CANNOT_OPEN });
});

test("a path that leaves the repository is never opened", (t) => {
  const outside = repository(t);
  const root = repository(t);
  const secret = join(outside, "evals/cases.json");
  for (const path of [secret, relative(root, secret), `x/../${relative(root, secret)}`]) {
    write(root, { [CHAT]: project({ cases: path, set: path, adapter: path }) });
    const paths = openedBy(t, root, () => assert.deepEqual(readRepository(root).files, {}));
    assert.ok(!paths.some((path) => path.includes("cases.json")), paths.join());
  }
});

test("a case file is looked for step by step, and never outside", (t) => {
  const outside = repository(t);
  const root = repository(t, {
    "evals/file": "",
    "evals/deep/x.json": "deep",
    "x.json": "top",
    "..x.json": "dots",
    " x .json ": "spaces",
    ["__proto__"]: "a name like any other",
  });
  const link = (target: string, path: string) => symlinkSync(target, join(root, path));
  link(outside, "outside");
  link("evals", "inside");
  link(join(root, "evals"), "absolute");
  link("nowhere", "broken");
  link("itself", "itself");
  link(".", "top");
  link("..", "parent");
  link("evals/deep", "deep");
  link(join(outside, "evals/cases.json"), "evals/linked.json");
  const text = { text: '[{ "id": "tide-table" }]\n' };
  const rows: [string, unknown][] = [
    ["evals/cases.json", text],
    ["evals\\cases.json", text],
    ["./evals//cases.json", text],
    ["evals/../evals/cases.json", text],
    ["inside/cases.json", text],
    ["absolute/cases.json", text],
    // From where the link leads, and not from where it stands.
    ["deep/../cases.json", text],
    ["top/x.json", { text: "top" }],
    ["top/../x.json", LEADS_OUTSIDE],
    ["parent", LEADS_OUTSIDE],
    [`parent/${basename(root)}/x.json`, LEADS_OUTSIDE],
    ["..x.json", { text: "dots" }],
    [" x .json ", { text: "spaces" }],
    ["__proto__", { text: "a name like any other" }],
    ["outside/evals/cases.json", LEADS_OUTSIDE],
    ["outside/evals/none.json", LEADS_OUTSIDE],
    ["evals/linked.json", LEADS_OUTSIDE],
    ["broken", CANNOT_OPEN],
    ["broken/cases.json", CANNOT_OPEN],
    ["itself/cases.json", CANNOT_OPEN],
    ["evals", CANNOT_OPEN],
    [`evals/${"x".repeat(300)}.json`, CANNOT_OPEN],
    ["evals/a\u0000b.json", CANNOT_OPEN],
    ["evals/none.json", undefined],
    ["none/cases.json", undefined],
    ["none/../evals/cases.json", undefined],
    ["evals/file/cases.json", undefined],
    ["evals/file/../cases.json", undefined],
  ];
  for (const [path, expected] of rows) assert.deepEqual(caseFile(root, path), expected, path);
});

test("a repository reached through a link is read like any other", (t) => {
  const root = repository(t);
  const link = join(temporaryFolder(t), "link");
  symlinkSync(root, link);
  assert.deepEqual(readRepository(link), readRepository(root));
  assert.deepEqual(readProjects(link), readProjects(root));
});

test("a named pipe is not opened, because that would wait for ever", (t) => {
  const root = repository(t);
  const { status } = spawnSync("mkfifo", [join(root, "evals/pipe")]);
  assert.equal(status, 0);
  const paths = openedBy(t, root, () =>
    assert.deepEqual(caseFile(root, "evals/pipe"), CANNOT_OPEN),
  );
  assert.ok(!paths.includes("evals/pipe"));
});

test("a case file and a validation set cross as their own text, unless it is not UTF-8", (t) => {
  const texts: [string | Buffer, DataFile][] = [
    ["not JSON é", { text: "not JSON é" }],
    ["", { text: "" }],
    ["\ufeff[]", { text: "[]" }],
    [Buffer.from([0x5b, 0x22, 0xe9, 0x22, 0x5d]), "not_text"],
  ];
  const root = repository(t, { [CHAT]: project({ cases: "c.json", set: "s.json" }) });
  for (const [content, expected] of texts) {
    write(root, { "c.json": content, "s.json": "[1]" });
    assert.deepEqual(readRepository(root).files, { "c.json": expected, "s.json": { text: "[1]" } });
    write(root, { "c.json": "[2]", "s.json": content });
    assert.deepEqual(readRepository(root).files, { "c.json": { text: "[2]" }, "s.json": expected });
  }
});

test("a file with several uses is opened once", (t) => {
  const path = "evals/cases.json";
  const root = repository(t, {
    [CHAT]: project({ cases: path }, { cases: path, set: path, adapter: path }),
    ".sonometer/projects/other.toml": project({ cases: path }),
  });
  const paths = openedBy(t, root, () => {
    const { files } = readRepository(root);
    assert.deepEqual(files, { [path]: { text: HARBOUR_DESK[path] } });
  });
  assert.equal(paths.filter((opened) => opened === path).length, 1);
});

test("an adapter is there only when a file is, inside or outside", (t) => {
  const outside = repository(t, { "only.ts": "" });
  const root = repository(t);
  symlinkSync(join(outside, "evals/cases.json"), join(root, "outside.ts"));
  symlinkSync("evals/cases.json", join(root, "inside.ts"));
  symlinkSync("nowhere", join(root, "broken.ts"));
  symlinkSync("/dev/zero", join(root, "device.ts"));
  symlinkSync(join(outside, "evals"), join(root, "out"));
  // A `..` counts from where the link leads, and not from where it stands.
  const there = ["outside.ts", "inside.ts", "evals/cases.json", "out/cases.json", "out/../only.ts"];
  const nowhere = [
    "broken.ts",
    "evals",
    "none.ts",
    "device.ts",
    "out",
    "out/none.ts",
    "out/..",
    "out/../inside.ts",
  ];
  const names = [...there, ...nowhere];
  write(root, { [CHAT]: project(...names.map((adapter) => ({ adapter }))) });
  const paths = openedBy(t, root, () =>
    assert.deepEqual(
      readRepository(root).files,
      Object.fromEntries(there.map((name) => [name, "not_opened"])),
    ),
  );
  assert.ok(!paths.some((path) => path.includes("cases.json")), paths.join());
});
