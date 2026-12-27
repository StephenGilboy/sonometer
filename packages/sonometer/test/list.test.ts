import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, readdirSync, rmSync, symlinkSync } from "node:fs";
import { join } from "node:path";
import { type TestContext, test } from "node:test";
import { list as ask } from "../src/core.ts";
import type { Entry, EntryKind, List } from "../types/answers.d.ts";
import { HARBOUR_DESK, temporaryFolder, write } from "./repository.ts";
import { assertPlain } from "./terms.ts";

/** Runs the built `sonometer list` in a folder. */
function list(folder: string, ...args: string[]) {
  const cli = join(import.meta.dirname, "../dist/cli.js");
  const result = spawnSync(process.execPath, [cli, "list", ...args], {
    encoding: "utf8",
    cwd: folder,
  });
  assertPlain(result.stdout + result.stderr);
  return { exitCode: result.status, stdout: result.stdout, stderr: result.stderr };
}

const KINDS: Record<string, EntryKind> = {
  Assertions: "assertion",
  Scorers: "scorer",
  "Model roles": "role",
  Metrics: "metric",
  "Stopping rules": "stopping_rule",
  Controls: "control",
  Scores: "score",
};
const OWN = " (this repository's own)";

/** Reads the plain text back into the entries it shows. */
function shown(text: string): unknown[] {
  const names = (found?: string) => (found === "none" ? [] : (found?.split(", ") ?? null));
  assert.ok(text.endsWith("\n") && !text.endsWith("\n\n"));
  const groups = text.split(/\n\n(?=\S)/);
  return groups.flatMap((group) => {
    const [heading = "", items = ""] = group.split("\n\n");
    return items.split(/\n(?= {2}\S)/).map((item) => {
      const [first = "", ...rest] = item.trimEnd().split("\n");
      const details = new Map(rest.map((line) => line.trim().split(/: (.*)/) as [string, string]));
      const entry = {
        kind: KINDS[heading],
        name: first.trim().replace(OWN, ""),
        scorer: details.get("Scorer") ?? null,
        inputs: names(details.get("Inputs")),
        fields: names(details.get("Other fields")),
        passes_when: details.get("Passes when") ?? null,
        own: first.endsWith(OWN),
      };
      for (const label of ["Scorer", "Inputs", "Other fields", "Passes when"])
        details.delete(label);
      assert.equal(details.size, 0, item);
      return entry;
    });
  });
}

/**
 * Runs it as text and as JSON, sees that both hold the same entries and that
 * all else is the same, and returns the own assertions after the catalogue.
 */
function run(folder: string) {
  const text = list(folder);
  const json = list(folder, "--json");
  const { format, entries, ...rest }: List = JSON.parse(json.stdout);
  assert.deepEqual([format, rest, json.stdout.split("\n").length], [1, {}, 2]);
  const inGroups = Object.values(KINDS).flatMap((kind) =>
    entries.filter((entry) => entry.kind === kind),
  );
  assert.deepEqual(shown(text.stdout), inGroups);
  assert.deepEqual([text.exitCode, text.stderr], [json.exitCode, json.stderr]);
  const shipped = ask("missing").list.entries;
  assert.deepEqual(entries.slice(0, shipped.length), shipped);
  const own = entries.slice(shipped.length).map(({ name, scorer }: Entry) => [name, scorer]);
  return { own, stderr: text.stderr, exitCode: text.exitCode };
}

const NOTHING_OWN = { own: [], stderr: "", exitCode: 0 };

/** A project file with one eval for each own assertion, scored by code. */
const owning = (...names: string[]) =>
  names
    .map(
      (name) => `[[eval]]\nassertions.${JSON.stringify(name)} = { use = "own", scorer = "code" }\n`,
    )
    .join("");

function repository(t: TestContext, files: Record<string, string> = {}): string {
  const root = temporaryFolder(t);
  write(root, { ...HARBOUR_DESK, ...files });
  return root;
}

test("with no .sonometer folder, the text is the catalogue under its headings", (t) => {
  const folder = temporaryFolder(t);
  assert.deepEqual(run(folder), NOTHING_OWN);
  assert.equal(
    list(folder).stdout,
    `Assertions

  not_contains
    Scorer: code
    Inputs: text
    Other fields: none
    Passes when: The text does not appear in what the target showed.
  contains_any
    Scorer: code
    Inputs: any_of
    Other fields: none
    Passes when: At least one of the texts appears.
  cost
    Scorer: code
    Inputs: multiple, calls, reference
    Other fields: none
    Passes when: The trial stays within the limits set against the reference case.
  model_graded
    Scorer: judge
    Inputs: none
    Other fields: question, verdicts, pass_verdicts
    Passes when: The judge returns one of the pass verdicts.

Scorers

  code
  judge
  person

Model roles

  target
  attacker
  judge

Metrics

  pass_rate
  attack_success_rate

Stopping rules

  fixed
  budget
  first_success
  until_reached

Controls

  named
  generated
  argued

Scores

  pass
  fail
  incomplete
`,
  );
});

test("an own assertion in two evals is one entry, marked as this repository's own", (t) => {
  const root = repository(t, { ".sonometer/projects/a.toml": owning("marker", "marker") });
  assert.deepEqual(run(root), { ...NOTHING_OWN, own: [["marker", "code"]] });
  assert.match(
    list(root).stdout,
    /pass verdicts\.\n {2}marker \(this repository's own\)\n {4}Scorer: code\n {4}Other fields: scorer\n\nScorers\n/,
  );
});

test("a .sonometer folder above the one it runs in is not found", (t) => {
  const root = repository(t, {
    ".sonometer/projects/a.toml": owning("marker"),
    "below/file": "",
  });
  assert.deepEqual(run(join(root, "below")), NOTHING_OWN);
});

test("without a projects folder, the catalogue is printed alone", (t) => {
  const root = repository(t);
  rmSync(join(root, ".sonometer/projects"), { recursive: true });
  assert.deepEqual(run(root), NOTHING_OWN);
});

const SHOW = "own assertions are not shown.";
const LINK = "is a link that leads outside the repository, so it was not opened and";
const REPLACE = "Replace the link with what it leads to.";

test("a project file that cannot be read is named, and the good ones are listed", (t) => {
  const outside = repository(t, { "a.toml": owning("outside") });
  const root = repository(t, {
    ".sonometer/projects/broken.toml": "a = 1\nb = ",
    ".sonometer/projects/good.toml": owning("marker"),
  });
  symlinkSync("itself.toml", join(root, ".sonometer/projects/itself.toml"));
  symlinkSync(join(outside, "a.toml"), join(root, ".sonometer/projects/linked.toml"));
  assert.deepEqual(run(root), {
    own: [["marker", "code"]],
    stderr: [
      `\`.sonometer/projects/broken.toml\` is not valid TOML on line 2, so its ${SHOW} Correct the TOML.\n`,
      `\`.sonometer/projects/itself.toml\` cannot be opened, so its ${SHOW} Make sure it is a file that you have permission to read.\n`,
      `\`.sonometer/projects/linked.toml\` ${LINK} its ${SHOW} ${REPLACE}\n`,
    ].join(""),
    exitCode: 2,
  });
});

test("a .sonometer or projects folder that leads outside is named, beside the catalogue", (t) => {
  const outside = repository(t, { ".sonometer/projects/a.toml": owning("outside") });
  for (const path of [".sonometer", ".sonometer/projects"]) {
    const root = repository(t);
    rmSync(join(root, path), { recursive: true });
    symlinkSync(join(outside, path), join(root, path));
    assert.deepEqual(run(root), {
      own: [],
      stderr: `\`${path}\` ${LINK} this repository's ${SHOW} ${REPLACE}\n`,
      exitCode: 2,
    });
  }
});

test("a fault in any other file changes nothing", (t) => {
  const root = repository(t, {
    ".sonometer/projects/a.toml": owning("marker"),
    ".sonometer/sonometer.toml": "not TOML",
    "evals/cases.json": "not JSON",
  });
  rmSync(join(root, ".sonometer/requirements.toml"));
  mkdirSync(join(root, ".sonometer/exceptions.toml"));
  assert.deepEqual(run(root), { ...NOTHING_OWN, own: [["marker", "code"]] });
});

test("it writes nothing and loads no adapter", (t) => {
  const root = repository(t);
  const before = readdirSync(root, { recursive: true });
  run(root);
  assert.deepEqual(readdirSync(root, { recursive: true }), before);
});

test("characters that would garble the terminal are escaped, and other letters are not", (t) => {
  const root = repository(t, {
    ".sonometer/projects/a.toml": owning(
      "\u001b[31mred\nline",
      "a\u2028b\u202ec\u009bd\u2029e",
      "é 日本 👩‍🚀",
    ),
    ".sonometer/projects/b\u0007\n.toml": "b = ",
  });
  const { stdout, stderr, exitCode } = list(root);
  assert.equal(exitCode, 2);
  for (const name of [
    "\\u{1b}[31mred\\u{a}line",
    "a\\u{2028}b\\u{202e}c\\u{9b}d\\u{2029}e",
    "é 日本 👩‍🚀",
  ]) {
    assert.ok(stdout.includes(`\n  ${name}${OWN}\n`), name);
  }
  assert.match(stderr, /^`\.sonometer\/projects\/b\\u\{7\}\\u\{a\}\.toml` is not .*\n$/);
  const json = list(root, "--json").stdout;
  assert.doesNotMatch(json.trimEnd(), /[\p{Cc}\p{Zl}\p{Zp}\p{Bidi_Control}]/u);
  const names = (JSON.parse(json) as List).entries.map(({ name }) => name);
  assert.ok(names.includes("\u001b[31mred\nline"));
  assert.ok(names.includes("a\u2028b\u202ec\u009bd\u2029e"));
});

test("anything but --json is refused with one sentence", (t) => {
  const folder = temporaryFolder(t);
  const unknown = (arg: string) =>
    `sonometer list doesn't know "${arg}", only --json and --help.\n`;
  const rows: [string[], string][] = [
    [["--colour"], unknown("--colour")],
    [["-json"], unknown("-json")],
    [["--json", "5"], unknown("5")],
    [["--json", "--"], unknown("--")],
    [["--cases", "5"], unknown("--cases")],
    [["--json", "--json"], "--json is given more than once.\n"],
    [["--json=yes"], "--json takes no value.\n"],
  ];
  for (const [args, stderr] of rows) {
    assert.deepEqual(list(folder, ...args), { exitCode: 2, stdout: "", stderr });
  }
});
