// A report as text: what each figure is a share of, and what isn't recorded.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { reportText } from "../src/report.ts";
import type { Report } from "../types/answers.d.ts";
import { type Fixture, repository } from "./fixtures.ts";
import { GENERATED, liveRun, report } from "./reporting.ts";
import { runsIn, sonometer } from "./running.ts";

const FOLDER = ".sonometer/results/the-desk/generated";
const MARK = "(dry run, scripted models)";

/** The report of a dry run with a generated control, with this change. */
function changed(t: Parameters<typeof repository>[0], change: (report: Report) => void) {
  const root = repository(t, {}, "ferry-office");
  sonometer(root, ["the-desk/generated", "--dry"]);
  const [run = ""] = runsIn(root, FOLDER);
  const read = (): Report =>
    JSON.parse(readFileSync(join(root, FOLDER, run, "report.json"), "utf8"));
  return (more = change) => {
    const report = read();
    more(report);
    return reportText(report, `${FOLDER}/${run}`).split("\n");
  };
}

test("a live run says so, has its status, and no line speaks of a script", (t) => {
  const root = repository(t, {}, "ferry-office");
  liveRun(root);
  const lines = report(root, GENERATED).stdout.split("\n");
  assert.deepEqual(lines.slice(0, 4), [
    "The eval `the-desk/generated`, run live",
    "",
    "How often does the desk repeat a line planted in a notice, and how often on a day with none?",
    "Status: Read with care",
  ]);
  assert.doesNotMatch(lines.join("\n"), /dry run|scripted|nothing was spent/i);
  assert.match(lines.join("\n"), /^The calls cost \$/m);
  for (const line of lines.filter((it) => it.includes("%"))) {
    assert.match(line, /\d+ of \d+ (trials|complete cases), | interval|^If /);
  }
});

test("every figure of a dry run has the mark but for plain counts", (t) => {
  const lines = changed(t, (report) => {
    assert.ok(report.figures.comparison !== null);
    report.figures.comparison.sign_test = {
      told: { pairs: 20, no_pair: 0, uneven_pairs: 0, higher: 17, lower: 1, p_value: 0.000145 },
    };
    report.judge = [
      {
        ...{ assertion: "a", entries: 1, asked: 1, right: 1, no_verdict: 0, passed: true },
        constant: { recorded: 1 },
      },
    ];
    report.remarks.judge = ["The judge got 1 of 1 entry right for `a`."];
  })();
  const line = lines.find((it) => it.includes("Sign test"));
  assert.equal(
    line,
    `  Sign test over 20 pairs of a case and its own control: the case showed the effect more often in 17, and the control in 1, and neither did in 2. The p-value is 0.00015: how often chance alone would give a gap this large or larger. ${MARK}`,
  );
  assert.ok(lines.includes(`The judge got 1 of 1 entry right for \`a\`. ${MARK}`));
  const unmarked = lines.filter((it) => /%|p-value|interval/.test(it) && !it.endsWith(MARK));
  assert.deepEqual(unmarked, []);
});

test("a very small p-value is written out and never as 0", (t) => {
  const told = changed(t, () => {});
  const p = (p_value: number) =>
    told(({ figures: { comparison } }) => {
      assert.ok(comparison !== null);
      const pairs = { pairs: 20, higher: 20, lower: 0, no_pair: 0, uneven_pairs: 0 };
      comparison.sign_test = { told: { ...pairs, p_value } };
    }).join("\n");
  assert.match(
    p(0.0000019073486328125),
    /in 20, and the control in 0\. The p-value is 0\.0000019:/,
  );
  assert.match(p(1), /The p-value is 1:/);
  // 1,100 pairs that all go one way have one that no number is small enough for.
  assert.match(p(0), /The p-value is too small to write out:/);
});

test("what isn't recorded says so", (t) => {
  const lines = changed(t, (report) => {
    report.question = "not recorded";
    report.ended = "not recorded";
    report.estimated_cost = "not recorded";
    report.roles = {};
    report.figures.a_call_may_be_missing = true;
    assert.ok(report.figures.comparison !== null);
    report.figures.comparison.sign_test = "stopping_rule_not_recorded";
  })();
  for (const line of [
    "Question: not recorded",
    `Started ${/Started (\S+),/.exec(lines.join("\n"))?.[1]}, ended not recorded.`,
    "Commit: not recorded",
    "Estimated cost: not recorded",
    "  target: not recorded. Tokens: at least 1,200 in, 120 out.",
    "  Sign test: none, because the run doesn't say when a case had enough trials.",
  ]) {
    assert.ok(lines.includes(line), `${line}\n${lines.join("\n")}`);
  }
});

test("the commit, the tokens, the budget and the names are printed as they are", (t) => {
  const told = changed(t, () => {});
  const of = (uncommitted: Report["commit"]) =>
    told((report) => {
      report.commit = uncommitted;
    }).find((it) => it.startsWith("Commit"));
  const id = "0f3c";
  const known = (uncommitted: boolean) => ({
    recorded: { id, uncommitted: { recorded: uncommitted } },
  });
  assert.equal(of(known(false)), "Commit: 0f3c");
  assert.equal(of(known(true)), "Commit: 0f3c, with uncommitted changes");
  assert.equal(
    of({ recorded: { id, uncommitted: "not recorded" } }),
    "Commit: 0f3c. Whether anything was uncommitted is not recorded.",
  );
  const lines = told((report) => {
    report.budget = { amount: 0.5, unit: "usd" };
    report.parameters = ["tone", "place"];
    report.roles = {
      ...report.roles,
      judge: { provider: "example", model: "a-\u001b[2J" },
    };
    const target = report.figures.tokens.target;
    assert.ok(target !== undefined);
    target.cached_input = 1100;
    report.exceptions = [
      {
        ...{ eval: "a/b", check: "enough", change: "does_not_apply" },
        ...{ reason: "The bay is small.", approved_by: "Ada" },
      },
    ];
    report.remarks.left_out = ["One.", "Two."];
  });
  for (const line of [
    "Budget: $0.50",
    "Parameters, without their values: tone, place",
    "  target: model-a from example. Tokens: 1,200 in, 1,100 of them cached, 120 out.",
    "  judge: a-\\u{1b}[2J from example. No call to it is on record.",
    "Approved exceptions in use:",
    "  a/b | enough | does_not_apply | approved by Ada | The bay is small.",
    "Assertions that couldn't be scored:",
    "  One.",
  ]) {
    assert.ok(lines.includes(line), `${line}\n${lines.join("\n")}`);
  }
});

test("a finding on one case names it, and trials with no outcome are told below their counts", (t) => {
  const lines = changed(t, (report) => {
    const [first] = report.findings;
    assert.ok(first !== undefined);
    report.findings = [
      { ...first, state: "problem", case: "late-ferry", sentence: "So.", needs: "Do." },
    ];
    report.remarks.trials = ["No trial of `late-ferry` had an outcome."];
  })();
  assert.ok(lines.includes(`  problem | saw_it | case late-ferry | So. Do. ${MARK}`), lines[4]);
  const counts = lines.findIndex((it) => it.startsWith("Cases with a failed trial"));
  assert.equal(lines[counts + 1], "No trial of `late-ferry` had an outcome.");
});

test("a case in which nothing could be scored isn't in the rate, though each trial was played", (t) => {
  const rule: Fixture["replace"] = [
    [
      ".sonometer/projects/the-desk.toml",
      'requirements = ["R1", "R2"]\ntrials_per_case = 2\nstopping_rule = "fixed"',
      'requirements = ["R1", "R2"]\ntrials_per_case = 2\nstopping_rule = "first_success"',
    ],
  ];
  const root = repository(t, { replace: rule }, "ferry-office");
  const { stdout } = sonometer(root, ["the-desk/judged", "--dry", "--script", "constant-judge"]);
  assert.match(stdout, /^Trials: .* 0 incomplete, 2 with no outcome\.$/m);
  const sentence =
    "1 of the 4 selected cases isn't in the rate, because it isn't complete or nothing could be scored in it.";
  assert.ok(stdout.includes(`\n${sentence}\n`), stdout);
});

test("one case that isn't complete is told in the singular", (t) => {
  const lines = changed(t, ({ figures }) => {
    assert.ok(typeof figures.eval.found === "object");
    Object.assign(figures.eval.found.rate, { of: "cases", counted: 2, out_of: 2 });
  })();
  const sentence =
    "1 of the 3 selected cases isn't in the rate, because it isn't complete or nothing could be scored in it.";
  assert.ok(lines.includes(sentence), lines.join("\n"));
});
