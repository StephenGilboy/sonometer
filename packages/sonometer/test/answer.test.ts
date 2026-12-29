// The whole answer as it comes out of the WebAssembly, for real files.
import assert from "node:assert/strict";
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { type TestContext, test } from "node:test";
import { check } from "../src/core.ts";
import { readRepository } from "../src/reader.ts";
import type { CheckAnswer, EvalAnswer, Exception, Finding } from "../types/answers.d.ts";
import {
  ALL,
  CASES,
  CHAT,
  EXAMPLE,
  FAULTS,
  type Fixture,
  OTHERS,
  PROJECTS,
  repository,
} from "./fixtures.ts";
import { fits, readSchema } from "./schema.ts";
import { assertPlain } from "./terms.ts";

const ask = (t: TestContext, fixture: Partial<Fixture> = {}): CheckAnswer =>
  check(readRepository(repository(t, fixture)));

const problems = ({ findings }: CheckAnswer) =>
  findings
    .filter(({ state }) => state === "problem")
    .map(({ check, file, field }) => (field === undefined ? [check, file] : [check, file, field]));

const EVAL: EvalAnswer = {
  id: "the-chat/planted-text",
  cases: CASES,
  status: "Not run yet",
  ...{ run: null, others: [], unreadable: [], remarks: [] },
  estimated_cost: 0.03168,
};

test("the complete example has no problem, two careful findings, three fine, three not known, and a cost", (t) => {
  const finding = (
    check: Finding["check"],
    state: Finding["state"],
    field: string | undefined,
    sentence: string,
    needs?: string,
  ): Finding => ({
    check,
    state,
    eval: EVAL.id,
    file: CHAT,
    ...(field === undefined ? {} : { field: `eval.planted-text.${field}` }),
    sentence,
    ...(needs === undefined ? {} : { needs }),
  });
  assert.deepEqual(ask(t, EXAMPLE), {
    format: 1,
    exit_code: 0,
    findings: [
      finding(
        "saw_it",
        "not known",
        "planted_text",
        "Only a run shows whether the target saw what is being tested.",
        "Run the eval.",
      ),
      finding(
        "happens_anyway",
        "careful",
        "control",
        "The control for every selected case is an argument, which no run tests.",
        "Use a control of the kind `named` or `generated`.",
      ),
      finding(
        "scorer_known",
        "fine",
        "assertions",
        "Every selected assertion is in the catalogue or is the repository's own.",
      ),
      finding(
        "scorer_tested",
        "fine",
        "assertions",
        "Code scores every selected assertion, so there is no judge to test.",
      ),
      finding(
        "picked_fairly",
        "fine",
        "stopping_rule",
        "Every case gets the same number of trials, whatever the results are.",
      ),
      finding(
        "independent",
        "not known",
        "trials_per_case",
        "A case may have up to 4 trials, and only a run shows whether failures bunch in one case.",
        "Run the eval.",
      ),
      finding(
        "finished",
        "not known",
        undefined,
        "Only a run shows whether every trial finished.",
        "Run the eval.",
      ),
      finding(
        "enough",
        "careful",
        "cases",
        "This eval selects 6 of 6 cases in its file, and it takes 13 for a confidence interval no wider than 25 points when nothing fails, which is a convention.",
        "Select at least 13 cases.",
      ),
    ],
    evals: [EVAL],
    runs_not_looked_at: null,
    files_hiding_evals: [],
    requirements_not_tested: [],
    files_hiding_requirements: [],
    exceptions: [],
  } satisfies CheckAnswer);
});

for (const fixture of [...FAULTS, ...Object.values<Fixture>(OTHERS)]) {
  const { name, exitCode, problems: expected = [] } = fixture;
  test(`${name}: exit code ${exitCode}, and only the problems that belong to it`, (t) => {
    const answer = ask(t, fixture);
    assert.deepEqual([problems(answer), answer.exit_code], [expected, exitCode]);
    assertPlain(JSON.stringify(answer));
  });
}

test("a cost that can't be told is not recorded, and never zero", (t) => {
  for (const [fixture, cases] of [
    [OTHERS.noPrice, CASES],
    [OTHERS.privateCases, "private:spring"],
    [OTHERS.noCases, null],
  ] as const) {
    assert.deepEqual(ask(t, fixture).evals, [{ ...EVAL, cases, estimated_cost: "not recorded" }]);
  }
});

test("a private case set is said to be one that can't be read", (t) => {
  const { findings } = ask(t, OTHERS.privateCases);
  const said = findings.filter(({ field }) => field?.endsWith(".cases.private"));
  assert.deepEqual(
    said.map(({ state, sentence }) => [state, sentence]),
    [["not known", "This case set is private and cannot be read here."]],
  );
});

test("a generated control costs as much as the cases that it covers", (t) => {
  assert.deepEqual(ask(t, OTHERS.generatedControl).evals, [{ ...EVAL, estimated_cost: 0.06336 }]);
});

test("an approved exception is listed as it is in the file", (t) => {
  const common = {
    eval: EVAL.id,
    reason: "It was agreed in an invented meeting.",
    approved_by: "Ada",
  };
  const removed = ask(t, OTHERS.checkRemoved);
  assert.deepEqual(removed.exceptions, [{ ...common, check: "saw_it", change: "does_not_apply" }]);
  assert.ok(!removed.findings.some(({ check }) => check === "saw_it"));
  const changed = ask(t, OTHERS.widthChanged);
  assert.deepEqual(changed.exceptions, [
    { ...common, check: "enough", change: "threshold", threshold: "fine_width", value: 50 },
  ]);
  assert.equal(changed.findings.find(({ check }) => check === "enough")?.state, "fine");
});

test("with no projects, there are no evals and nothing hides one", (t) => {
  const empty = repository(t, OTHERS.noProjects);
  mkdirSync(join(empty, PROJECTS));
  for (const root of [repository(t, OTHERS.noProjects), empty]) {
    assert.deepEqual(check(readRepository(root)), {
      format: 1,
      exit_code: 0,
      findings: [],
      evals: [],
      runs_not_looked_at: null,
      files_hiding_evals: [],
      requirements_not_tested: ["R1"],
      files_hiding_requirements: [],
      exceptions: [],
    });
  }
});

test("a file that may hold evals is named, and never passed off as having none", (t) => {
  for (const [fixture, file] of [
    [OTHERS.nothingThere, ".sonometer"],
    [OTHERS.linkedRoot, ".sonometer"],
    [OTHERS.linkedProjects, PROJECTS],
    [OTHERS.linkedProject, CHAT],
    [OTHERS.evalIsText, CHAT],
  ] as const) {
    const { evals, files_hiding_evals, requirements_not_tested, files_hiding_requirements } = ask(
      t,
      fixture,
    );
    assert.deepEqual(
      { evals, files_hiding_evals, requirements_not_tested, files_hiding_requirements },
      {
        evals: [],
        files_hiding_evals: [file],
        requirements_not_tested: null,
        files_hiding_requirements: [file],
      },
      fixture.name,
    );
  }
});

// `assert.deepEqual` takes any type. These take one each, and read every field
// by its name, so `tsc` stops when one is renamed or changes its type in Rust.
const text = (value: string) => {
  assert.equal(typeof value, "string");
  return value;
};
/** Left out when there is none, and never null. */
const maybe = (name: string, value?: string) =>
  value === undefined ? {} : { [name]: text(value) };
const readFinding = (it: Finding) => ({
  check: text(it.check),
  state: text(it.state),
  ...maybe("eval", it.eval),
  ...maybe("case", it.case),
  file: text(it.file),
  ...maybe("field", it.field),
  sentence: text(it.sentence),
  ...maybe("needs", it.needs),
});
const readEval = (it: EvalAnswer) => ({
  id: text(it.id),
  cases: it.cases === null ? null : text(it.cases),
  status: text(it.status),
  // What the runs say has its own test, in `check-runs.test.ts`.
  run: it.run,
  others: it.others,
  unreadable: it.unreadable,
  remarks: it.remarks,
  estimated_cost: it.estimated_cost === "not recorded" ? "not recorded" : it.estimated_cost + 0,
});
const readException = (it: Exception) => ({
  eval: text(it.eval),
  check: text(it.check),
  reason: text(it.reason),
  approved_by: text(it.approved_by),
  change: text(it.change),
  ...(it.change === "threshold" ? { threshold: text(it.threshold), value: it.value + 0 } : {}),
});

test("the type of the answer names every field that comes, and no other", (t) => {
  for (const fixture of ALL) {
    const answer = ask(t, fixture);
    const read = {
      format: answer.format + 0,
      exit_code: answer.exit_code + 0,
      findings: answer.findings.map(readFinding),
      evals: answer.evals.map(readEval),
      runs_not_looked_at:
        answer.runs_not_looked_at === null ? null : text(answer.runs_not_looked_at),
      files_hiding_evals: answer.files_hiding_evals.map(text),
      requirements_not_tested: answer.requirements_not_tested?.map(text) ?? null,
      files_hiding_requirements: answer.files_hiding_requirements.map(text),
      exceptions: answer.exceptions.map(readException),
    };
    assert.deepEqual(answer, read, fixture.name);
  }
});

test("every answer fits its schema, and one with a fault doesn't", (t) => {
  const schema = readSchema("check");
  for (const fixture of ALL) assert.ok(fits(schema, ask(t, fixture)), fixture.name);
  const answer = ask(t, OTHERS.widthChanged);
  const { format, ...without } = answer;
  for (const faulty of [
    without,
    { ...answer, format: String(format) },
    { ...answer, colour: "red" },
    { ...answer, findings: answer.findings.map((it) => ({ ...it, needs: null })) },
    { ...answer, evals: [{ ...EVAL, estimated_cost: "free" }] },
    { ...answer, exceptions: answer.exceptions.map((it) => ({ ...it, value: undefined })) },
  ]) {
    assert.ok(!fits(schema, JSON.parse(JSON.stringify(faulty))), JSON.stringify(faulty));
  }
});
