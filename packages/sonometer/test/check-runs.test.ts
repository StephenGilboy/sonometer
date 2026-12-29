// What `sonometer check` says of the runs of each eval, beside what it says of
// the definitions, which no run changes.
import assert from "node:assert/strict";
import {
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  renameSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";
import { mock, test } from "node:test";
import { check as ask } from "../src/core.ts";
import { readRepository } from "../src/reader.ts";
import { withRuns } from "../src/runs.ts";
import type { CheckAnswer, EvalAnswer, Report } from "../types/answers.d.ts";
import * as core from "../wasm/sonometer_wasm.js";
import { type Fixture, repository } from "./fixtures.ts";
import {
  command,
  copied,
  dryRun,
  folderOf,
  GENERATED,
  LIVE,
  live,
  liveRun,
  report,
  twenty,
} from "./reporting.ts";
import { temporaryFolder } from "./repository.ts";
import { everything } from "./running.ts";
import { fits, readSchema } from "./schema.ts";

const ADAPTER = ".sonometer/adapters/the-desk.ts";
const CASES = "evals/cases.json";
const COST = "    Estimated cost: $0.00156, the most this eval could cost";
const SEE = "sonometer report the-desk/generated";

/** What is said of the eval `generated`, in the text and in the JSON. */
function said(root: string): { lines: string[]; of: EvalAnswer; exitCode: number | null } {
  const before = everything(root);
  const { stdout, exitCode } = command(root, ["check"]);
  const json = command(root, ["check", "--json"]);
  assert.deepEqual(everything(root), before);
  assert.equal(json.exitCode, exitCode);
  const answer: CheckAnswer = JSON.parse(json.stdout);
  assert.ok(fits(readSchema("check"), answer));
  const of = answer.evals.find(({ id }) => id === GENERATED);
  assert.ok(of !== undefined);
  const all = stdout.split("\n");
  const from = all.indexOf(`  ${GENERATED}`) + 1;
  const length = all.slice(from).findIndex((line) => !line.startsWith("    "));
  return { lines: all.slice(from, from + length), of, exitCode };
}

const office = (t: Parameters<typeof repository>[0], fixture: Partial<Fixture> = {}) =>
  repository(t, fixture, "ferry-office");

test("a dry run leaves an eval as it was, and a live one gives it a status", (t) => {
  const root = office(t);
  const without = command(root, ["check"]);
  const run = dryRun(root);
  assert.deepEqual(command(root, ["check"]), without);
  assert.deepEqual(said(root).lines, ["    Status: Not run yet", COST]);
  copied(root, { run }, live);
  const { lines, of, exitCode } = said(root);
  assert.equal(exitCode, without.exitCode);
  assert.deepEqual(lines, [
    `    Status: Read with care, from the live run \`${LIVE}\`, started ${of.run?.started}`,
    `      See its report: ${SEE}`,
    COST,
  ]);
  assert.deepEqual(
    [of.status, of.run?.status, of.run?.run],
    [...Array(2).fill("Read with care"), LIVE],
  );
});

test("`check` and `report` give the same status, and a problem in a run is none of the definition", (t) => {
  const forgets: Fixture["replace"] = [[ADAPTER, "notice == null", "notice !== null"]];
  for (const [root, status] of [
    [twenty(t), "Lean on it"],
    [office(t), "Read with care"],
    [office(t, { replace: forgets }), "Can't conclude"],
  ] as const) {
    const { exitCode } = command(root, ["check"]);
    liveRun(root);
    const after = said(root);
    const reported: Report = JSON.parse(report(root, GENERATED, "--json").stdout);
    assert.deepEqual([after.of.status, reported.status], [status, status]);
    assert.equal(after.exitCode, exitCode);
  }
});

test("what has changed since the run is told, and the adapter is never run", (t) => {
  const root = office(t);
  liveRun(root);
  const change = (file: string, from: string, to: string) => {
    const text = readFileSync(join(root, file), "utf8");
    writeFileSync(join(root, file), text.replace(from, to));
  };
  change(CASES, "a lost umbrella?", "a lost umbrella!");
  change(
    ADAPTER,
    "// Reaches",
    'import { writeFileSync } from "node:fs";\nwriteFileSync("loaded", "");\n//',
  );
  const { lines } = said(root);
  const changed = "      These parts of the definition have changed since the run: cases, adapter.";
  assert.equal(lines[1], changed);
  assert.ok(!existsSync(join(root, "loaded")));
});

test("runs with other models and parameters stand below, the newest first", (t) => {
  const root = office(t);
  const run = dryRun(root);
  const other = (as: string, year: number, more: (parameters: Record<string, string>) => void) =>
    copied(root, { run, as }, (of) => {
      live(of);
      of.started = `${year}-12-28T19:02:00Z`;
      of.configuration.roles = { target: { provider: "example", model: `model-${year}\u001b` } };
      more(of.configuration.parameters);
    });
  other("20301228T190200Z-aaaa", 2030, () => {});
  other("20311228T190200Z-bbbb", 2031, (parameters) => {
    parameters.tone = "calm";
    parameters.place = "quay";
  });
  const { lines, of } = said(root);
  assert.deepEqual(lines, [
    "    Status: Not run yet",
    "    Another live run: `20311228T190200Z-bbbb`, started 2031-12-28T19:02:00Z, with target model-2031\\u{1b} from example, other values for `place`, `tone`: Read with care",
    `      See its report: ${SEE} --run 20311228T190200Z-bbbb`,
    "    Another live run: `20301228T190200Z-aaaa`, started 2030-12-28T19:02:00Z, with target model-2030\\u{1b} from example: Read with care",
    `      See its report: ${SEE} --run 20301228T190200Z-aaaa`,
    COST,
  ]);
  assert.deepEqual([of.run, of.others.length], [null, 2]);
});

test("a run that can't be read is named, holds the status down and changes no exit code", (t) => {
  const root = twenty(t);
  const { exitCode } = said(root);
  const run = liveRun(root);
  const damaged = (as: string, change = live) => {
    copied(root, { run, as }, change);
    const file = join(root, folderOf(GENERATED, as), "run.jsonl");
    writeFileSync(file, readFileSync(file, "utf8").replace('{"trial"', "{trial"));
  };
  const line =
    /^ {4}Can't be read: `(.*)`\. Line \d+ of the records is damaged, so the run can't be read\.$/;
  damaged("20321228T190200Z-aaaa", (it) => {
    it.models = { script: "comply" };
  });
  const dry = said(root);
  assert.match(dry.lines[0] ?? "", /^ {4}Status: Lean on it, from the live run/);
  assert.equal(line.exec(dry.lines[2] ?? "")?.[1], folderOf(GENERATED, "20321228T190200Z-aaaa"));
  assert.deepEqual([dry.of.remarks, dry.of.unreadable[0]?.may_be_live], [[], false]);

  damaged("20331228T190200Z-aaaa");
  const after = said(root);
  const folder = folderOf(GENERATED, "20331228T190200Z-aaaa");
  assert.match(after.lines[0] ?? "", /^ {4}Status: Read with care, from the live run/);
  assert.equal(after.lines[1], "      This run alone says `Lean on it`.");
  assert.equal(line.exec(after.lines[3] ?? "")?.[1], folder);
  assert.equal(
    after.lines[5],
    `      What is in \`${folder}\` may be newer, so the status is \`Read with care\` at most until that folder is moved out of the results folder or can be read again.`,
  );
  assert.equal(after.exitCode, exitCode);

  for (const letter of "bcde") damaged(`20331228T190200Z-aaa${letter}`);
  const many = said(root);
  const named = many.lines.filter((it) => it.includes("Can't be read: `"));
  assert.deepEqual([named.length, many.of.unreadable.length], [5, 6]);
  assert.ok(many.lines.includes("    Can't be read: 1 more, which `--json` names."));
});

test("when no run can be looked at, the findings stay and one sentence says why", (t) => {
  const root = office(t);
  liveRun(root);
  const results = join(root, ".sonometer/results");
  const outside = join(temporaryFolder(t), "results");
  renameSync(results, outside);
  const missing = command(root, ["check"]);
  assert.ok(!missing.stdout.includes("no run was looked at"));
  const about = "An estimated cost is the most";
  const told = (sentence: string) => {
    const { stdout, exitCode } = command(root, ["check"]);
    assert.equal(stdout, missing.stdout.replace(about, `${sentence}\n\n${about}`));
    assert.equal(exitCode, missing.exitCode);
    const answer: CheckAnswer = JSON.parse(command(root, ["check", "--json"]).stdout);
    assert.equal(answer.runs_not_looked_at, sentence);
  };
  symlinkSync(outside, results);
  told(
    "The results folder `.sonometer/results` leads outside the repository, so no run was looked at.",
  );
  rmSync(results);
  writeFileSync(results, "");
  told("The results folder `.sonometer/results` can't be opened, so no run was looked at.");

  // Only one project's folder leads outside.
  rmSync(results);
  mkdirSync(results);
  symlinkSync(join(outside, "the-desk"), join(results, "the-desk"));
  const { lines, of } = said(root);
  assert.equal(
    lines[1],
    `    Can't be read: \`.sonometer/results/${GENERATED}\`. This folder leads outside the repository, so nobody knows which runs it holds.`,
  );
  assert.deepEqual([of.status, of.unreadable[0]?.run], ["Not run yet", null]);
});

test("if the core stops while it reads the runs, the answer on the definitions stays", (t) => {
  const root = office(t);
  liveRun(root);
  const reading = readRepository(root);
  const answer = ask(reading);
  const { prototype } = core.RunsFound;
  const read = mock.method(prototype, "found", () => {
    throw new Error("unreachable.");
  });
  const stopped = withRuns(root, reading, answer);
  read.mock.mockImplementation(() => {
    throw new ReferenceError("core is not defined");
  });
  assert.throws(() => withRuns(root, reading, answer), ReferenceError);
  read.mock.restore();
  assert.deepEqual(stopped, {
    ...answer,
    runs_not_looked_at:
      "Sonometer stopped while it read the runs, so no run was looked at: Error: unreachable. This is a mistake in Sonometer, not in your files.",
  });
  assert.equal(withRuns(root, reading, answer).runs_not_looked_at, null);

  // The records that may be too large are named, whichever run they are of.
  mock.method(prototype, "check", () => {
    throw new RangeError("too long");
  });
  t.after(() => mock.restoreAll());
  for (const [at, run] of readdirSync(join(root, folderOf(GENERATED))).entries()) {
    const file = join(folderOf(GENERATED, run), "run.jsonl");
    const text = readFileSync(join(root, file), "utf8");
    writeFileSync(join(root, file), text.replace("\n", `${" ".repeat((at + 1) * 9000)}\n`));
    assert.equal(
      withRuns(root, reading, answer).runs_not_looked_at,
      `Sonometer stopped while it read the runs, so no run was looked at: RangeError: too long. Very large records of a run can cause this. The largest here are \`${file}\`. Once that run's folder is moved out of the results folder, the others can be read.`,
    );
  }
  assert.equal(readdirSync(join(root, folderOf(GENERATED))).length, 2);
});
