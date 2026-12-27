import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, test } from "node:test";
import { casesNeeded, plannedIntervals } from "../src/core.ts";
import { assertPlain } from "./terms.ts";

const emptyFolder = mkdtempSync(join(tmpdir(), "sonometer-"));
after(() => rmSync(emptyFolder, { recursive: true, force: true }));

/** Runs the built `sonometer plan` in a folder with nothing in it. */
function plan(line: string) {
  const cli = join(import.meta.dirname, "../dist/cli.js");
  const args = line.split(" ").filter((arg) => arg !== "");
  const result = spawnSync(process.execPath, [cli, "plan", ...args], {
    encoding: "utf8",
    cwd: emptyFolder,
  });
  assertPlain(result.stdout + result.stderr);
  return { exitCode: result.status, stdout: result.stdout, stderr: result.stderr };
}

function answer(line: string): string {
  const { exitCode, stdout, stderr } = plan(line);
  assert.deepEqual([exitCode, stderr], [0, ""], line);
  return stdout;
}

const CONFIDENCE =
  "A confidence interval is the range of true rates that fit a result, worked out so that it holds the true rate at least 95 times in 100.";
const BETWEEN =
  "The trials interval is right if repeated trials of a case are independent, and the cases interval is right if they always agree, so the right width is usually between the two.";
const NEITHER = "Neither interval covers cases unlike the ones you test.";
const ONCE =
  "The cases interval counts each case once, so more trials of the same cases don't narrow it.";
const UNLIKE = "It doesn't cover cases unlike the ones you test.";

const intervals = (opening: string, trials: string, cases: string) =>
  `${opening}\n\n  Trials interval  ${trials}\n  Cases interval   ${cases}\n\n${CONFIDENCE}\n${BETWEEN}\n${NEITHER}\n`;
const needed = (sentence: string) => `${sentence}\n\n${CONFIDENCE}\n${ONCE}\n${UNLIKE}\n`;

test("with a rate, both intervals are for that rate, which is never called a failure or a success", () => {
  const text = answer("--cases 5 --trials 4 --rate 0.2");
  assert.equal(text, intervals("If the rate comes out at 20%:", "5.7% to 43.7%", "0.5% to 71.6%"));
  assert.doesNotMatch(text, /fail|pass|succe/i);
});

test("without a rate, both intervals are for the share of trials that fail, when none do", () => {
  assert.equal(
    answer("--cases 6 --trials 4"),
    intervals(
      "If no trial fails, the true share of trials that fail could still be:",
      "0% to 14.2%",
      "0% to 45.9%",
    ),
  );
});

test("a rate of 0 that was asked for is named", () => {
  const expected = intervals("If the rate comes out at 0%:", "0% to 14.2%", "0% to 45.9%");
  for (const zero of ["0", "-0", "0.0"]) {
    assert.equal(answer(`--cases 6 --trials 4 --rate ${zero}`), expected);
  }
});

test("a width gives the cases needed", () => {
  assert.equal(
    answer("--width 25"),
    needed(
      "If no trial fails, you need 13 cases for a cases interval 25 percentage points wide or narrower.",
    ),
  );
});

test("one case and one point are singular, and a large number is grouped", () => {
  assert.match(answer("--width 100"), /you need 1 case for a cases interval 100 percentage points/);
  assert.match(answer("--width 1"), /you need 368 cases for a cases interval 1 percentage point w/);
  assert.match(answer("--width 0.1"), /you need 3,688 cases for .* 0\.1 percentage points wide/);
});

test("a rate prints exactly, with no zeros at the end", () => {
  const rows = {
    "0.07": "7%",
    "0.57": "57%",
    "0.125": "12.5%",
    "0.1234": "12.34%",
    "0.29": "29%",
    "1": "100%",
  };
  for (const [rate, percentage] of Object.entries(rows)) {
    const text = answer(`--cases 5 --trials 4 --rate ${rate}`);
    assert.ok(text.startsWith(`If the rate comes out at ${percentage}:\n`), text);
  }
});

test("only a bound of exactly 0 or 1 prints without a decimal place", () => {
  assert.match(answer("--cases 5 --trials 4 --rate 1"), /Cases interval {3}47\.8% to 100%\n/);
  // 1 of 1,000,000 is above 0, and all but 1 is below 1.
  const rare = answer("--cases 1000000 --trials 1 --rate 0.000001");
  assert.match(rare, /Cases interval {3}0\.0% to 0\.0%\n/);
  const common = answer("--cases 1000000 --trials 1 --rate 0.999999");
  assert.match(common, /Cases interval {3}100\.0% to 100\.0%\n/);
});

const JSON_ANSWERS: [string, object, string[]][] = [
  [
    "--cases 5 --trials 4 --rate 0.2",
    plannedIntervals(5, 4, 0.2),
    ["format", "cases", "trials", "rate", "trials_interval", "cases_interval"],
  ],
  [
    "--cases 6 --trials 4",
    plannedIntervals(6, 4),
    ["format", "cases", "trials", "rate", "trials_interval", "cases_interval"],
  ],
  ["--width 25", casesNeeded(25), ["format", "width", "cases_needed"]],
];
for (const [line, reply, fields] of JSON_ANSWERS) {
  test(`${line} --json prints one object with the core's own figures`, () => {
    const printed = JSON.parse(answer(`${line} --json`));
    assert.deepEqual({ answer: printed }, reply);
    assert.deepEqual(Object.keys(printed), fields);
    assert.equal(answer(`--json ${line}`), answer(`${line} --json`));
  });
}

test("arguments are accepted in any order, with =, and as any decimal number", () => {
  const expected = answer("--cases 5 --trials 20 --rate 0.5");
  for (const line of [
    "--rate 0.5 --trials 20 --cases 5",
    "--cases=5 --trials=20 --rate=.5",
    "--cases 5.0 --trials 2e+1 --rate +5E-1",
  ]) {
    assert.equal(answer(line), expected, line);
  }
});

const NOTHING =
  "Give --cases and --trials to see how much you would know, or --width to see how many cases you need.";
const ALONE = "--width can't be combined with --cases, --trials or --rate.";
const RATE = "--rate needs a number, such as 0.2.";
const unknown = (arg: string) =>
  `sonometer plan doesn't know "${arg}", only --cases, --trials, --rate, --width, --json and --help.`;

const REFUSALS: Record<string, string> = {
  "": NOTHING,
  "--cases 5": "--cases needs --trials too, which is the number of trials for each case.",
  "--cases 5 --rate 0.2":
    "--cases needs --trials too, which is the number of trials for each case.",
  "--trials 4": "--trials needs --cases too, which is the number of cases.",
  "--rate 0.2": "--rate needs --cases and --trials too.",
  "--cases 0 --trials 4": "There must be at least 1 case.",
  "--cases -1 --trials 4": "There must be at least 1 case.",
  "--cases 1.5 --trials 4": "The number of cases must be a whole number.",
  "--cases 5 --trials 1.5": "The number of trials for each case must be a whole number.",
  "--cases 5 --trials 4 --rate 1.2": "The rate must be from 0 to 1.",
  "--cases 5 --trials 4 --rate 20%": RATE,
  "--width 0": "The width must be more than 0 points and at most 100.",
  "--width 25 --cases 5": ALONE,
  "--trials 4 --width 25": ALONE,
  "--width 25 --rate 0.2": ALONE,
  "--cases 5 --cases 6": "--cases is given more than once.",
  "--width 25 --width 25": "--width is given more than once.",
  "--colour": unknown("--colour"),
  "--colour=red --width 25": unknown("--colour"),
  "--width 25 -w": unknown("-w"),
  "-cases 5 --trials 4": unknown("-cases"),
  "-width=25": unknown("-width"),
  "--colour=a\nb": unknown("--colour"),
  "\u001b[2J": unknown("\\u{1b}[2J"),
  "--width 25 --": unknown("--"),
  "--width 25 5": unknown("5"),
  "--width 25 --toString": unknown("--toString"),
  "--cases": "--cases needs a number, such as 5.",
  "--trials x": "--trials needs a number, such as 4.",
  "--width x": "--width needs a number, such as 25.",
  "--rate=": RATE,
  "--rate --cases 5": RATE,
  "--rate 0x1": RATE,
  "--rate .": RATE,
  "--rate NaN": RATE,
  "--rate Infinity": RATE,
  "--rate 1e999": RATE,
};
for (const [line, sentence] of Object.entries(REFUSALS)) {
  test(`"plan ${line}" exits 2 with one sentence, with or without --json`, () => {
    const refused = { exitCode: 2, stdout: "", stderr: `${sentence}\n` };
    assert.deepEqual(plan(line), refused);
    assert.deepEqual(plan(`--json ${line}`), refused);
  });
}

test("--json is given once, with no value", () => {
  assert.equal(plan("--width 25 --json=yes").stderr, "--json takes no value.\n");
  assert.equal(plan("--width 25 --json --json").stderr, "--json is given more than once.\n");
});
