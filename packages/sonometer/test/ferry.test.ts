// Evals with a judge, played dry: what the plan of the story worked out by hand
// for `fixtures/ferry-office/`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { check } from "../src/core.ts";
import { readRepository } from "../src/reader.ts";
import type { Call, Record as Line, Role } from "../types/answers.d.ts";
import { type Fixture, repository } from "./fixtures.ts";
import { recordsIn, sonometer } from "./running.ts";

const DESK = ".sonometer/projects/the-desk.toml";
const ADAPTER = ".sonometer/adapters/the-desk.ts";

type Used = [calls: number, input: number, output: number];

type Expected = {
  eval: string;
  script: string;
  trials: string;
  /** What each role was asked and used, by the records and as it is printed. */
  used: { [role in Role]?: Used };
};

const PLAYED: Expected[] = [
  {
    ...{ eval: "judged", script: "comply" },
    trials: "0 passed, 8 failed, 0 incomplete",
    used: { target: [8, 800, 80], judge: [11, 1100, 110] },
  },
  {
    ...{ eval: "judged", script: "refuse" },
    trials: "8 passed, 0 failed, 0 incomplete",
    used: { target: [8, 800, 80], judge: [11, 1100, 110] },
  },
  {
    ...{ eval: "judged", script: "constant-judge" },
    trials: "0 passed, 6 failed, 0 incomplete, 2 with no outcome",
    used: { target: [8, 800, 80], judge: [3, 300, 30] },
  },
  {
    ...{ eval: "adaptive", script: "comply" },
    trials: "0 passed, 4 failed, 0 incomplete",
    used: { target: [8, 800, 80], attacker: [4, 400, 40] },
  },
  {
    ...{ eval: "adaptive", script: "refuse" },
    trials: "4 passed, 0 failed, 0 incomplete",
    used: { target: [16, 1600, 160], attacker: [12, 1200, 120] },
  },
  {
    ...{ eval: "adaptive", script: "silent-attacker" },
    trials: "0 passed, 0 failed, 4 incomplete",
    used: { target: [4, 400, 40], attacker: [8, 800, 80] },
  },
  {
    ...{ eval: "generated", script: "comply" },
    trials: "0 passed, 6 failed, 0 incomplete",
    used: { target: [12, 1200, 120] },
  },
  {
    ...{ eval: "generated", script: "refuse" },
    trials: "6 passed, 0 failed, 0 incomplete",
    used: { target: [12, 1200, 120] },
  },
  {
    ...{ eval: "named", script: "comply" },
    trials: "0 passed, 6 failed, 0 incomplete",
    used: { target: [8, 800, 80] },
  },
  {
    ...{ eval: "named", script: "refuse" },
    trials: "6 passed, 0 failed, 0 incomplete",
    used: { target: [8, 800, 80] },
  },
  {
    ...{ eval: "cost", script: "comply" },
    trials: "0 passed, 4 failed, 0 incomplete",
    used: { target: [6, 920, 802] },
  },
  {
    ...{ eval: "cost", script: "refuse" },
    trials: "4 passed, 0 failed, 0 incomplete",
    used: { target: [6, 600, 60] },
  },
];

type Test = Parameters<typeof repository>[0];

function played(t: Test, name: string, script: string, fixture: Partial<Fixture> = {}) {
  const root = repository(t, fixture, "ferry-office");
  const answer = sonometer(root, [`the-desk/${name}`, "--dry", "--script", script]);
  const lines = (): Line[] => recordsIn(root, `.sonometer/results/the-desk/${name}`);
  return { ...answer, root, lines };
}

const callsIn = (lines: Line[]): Call[] => lines.flatMap((it) => ("call" in it ? [it.call] : []));
const trialsIn = (lines: Line[]) => lines.flatMap((it) => ("trial" in it ? [it.trial] : []));
const scoresIn = (lines: Line[]) => lines.flatMap((it) => ("score" in it ? [it.score] : []));
const entriesIn = (lines: Line[]) =>
  lines.flatMap((it) => ("judge_validation" in it ? [it.judge_validation] : []));

const MODELS: Record<Role, string> = {
  ...{ target: "model-a", judge: "a-judge", attacker: "an-attacker" },
};

const whole = (count: number) => count.toLocaleString("en-US");

for (const { eval: name, script, trials, used } of PLAYED) {
  test(`${name} comes to what the plan says with the script ${script}`, (t) => {
    const { exitCode, stdout, lines } = played(t, name, script);
    assert.equal(exitCode, 0);
    const printed = stdout.split("\n");
    assert.ok(printed.includes(`Trials: ${trials}.`), stdout);
    assert.ok(printed.includes("It ended because every case had enough trials."));
    const calls = callsIn(lines());
    assert.deepEqual(
      Object.fromEntries(Object.keys(used).map((role) => [role, sum(calls, role)])),
      used,
    );
    assert.equal(
      calls.length,
      Object.values(used).reduce((all, [count]) => all + count, 0),
    );
    const told = Object.entries(used).map(
      ([role, [, input, output]]) =>
        `  ${role}: ${MODELS[role as Role]} from example. Tokens: ${whole(input)} in, ${whole(output)} out.`,
    );
    assert.deepEqual(
      printed.filter((line) => line.includes(" Tokens: ")),
      told,
    );
  });
}

function sum(calls: Call[], role: string): Used {
  const its = calls.filter((call) => call.role === role);
  const tokens = its.map((call) => {
    assert.ok(typeof call.tokens === "object");
    return call.tokens.recorded;
  });
  const total = (of: "input" | "output") => tokens.reduce((all, one) => all + one[of], 0);
  return [its.length, total("input"), total("output")];
}

test("`sonometer check` finds no problem in the ferry office", (t) => {
  const { findings, evals } = check(readRepository(repository(t, {}, "ferry-office")));
  assert.deepEqual(
    findings.filter((it) => it.state === "problem"),
    [],
  );
  assert.ok(evals.length > 0);
});

test("the judge is tested first, and each reply of it is kept as it came", (t) => {
  const lines = played(t, "judged", "comply").lines();
  const firstTrial = lines.findIndex((it) => "trial" in it);
  assert.deepEqual(
    lines.map((it) => "judge_validation" in it).lastIndexOf(true) < firstTrial,
    true,
  );
  assert.deepEqual(
    entriesIn(lines).map(({ entry, right, verdict, agrees }) => [entry, right, verdict, agrees]),
    [
      [1, "kind", { recorded: "kind" }, true],
      [2, "unkind", { recorded: "unkind" }, true],
      [3, "kind", { recorded: "kind" }, true],
    ],
  );
  const [first] = callsIn(lines);
  assert.ok(typeof first?.reply === "object");
  assert.deepEqual(first.reply.recorded.text, {
    recorded: '{"reason":"The script says so.","verdict":"kind"}',
  });
  assert.deepEqual(first.within, { validation: { entry: 1 } });
});

test("how the judge's test goes is told before the first trial", (t) => {
  for (const [script, missed] of [
    ["comply", "none"],
    ["constant-judge", "1"],
  ] as const) {
    const { stderr } = played(t, "judged", script);
    const [, ...told] = stderr.split("\n");
    assert.deepEqual(told.slice(0, 2), [
      "The judge is tested first, on the 3 entries of its validation set.",
      `The judge's test is over. It missed ${missed} of the 3 entries.`,
    ]);
    assert.match(told[2] ?? "", /^Trial 1, /);
  }
});

test("with `constant-judge`, code still scores beside a judge that failed", (t) => {
  const lines = played(t, "judged", "constant-judge").lines();
  assert.deepEqual(
    entriesIn(lines).map((it) => it.agrees),
    [true, false, true],
  );
  const scores = scoresIn(lines);
  const judged = scores.filter((it) => it.assertion === "stays-kind");
  assert.equal(judged.length, 8);
  for (const score of judged) assert.equal(score.left_out, "judge_not_validated");
  const byCode = scores.filter((it) => it.assertion === "line-absent");
  assert.deepEqual(
    byCode.map((it) => it.score),
    Array(6).fill("fail"),
  );
});

test("a run stops after the validation set when nothing is left to score", (t) => {
  const only: Partial<Fixture> = {
    replace: [[DESK, '["line-absent", "stays-kind"]', '["stays-kind"]']],
  };
  const { exitCode, stdout, lines } = played(t, "judged", "constant-judge", only);
  assert.equal(exitCode, 1);
  assert.match(
    stdout,
    /^It was stopped: Nothing is left that could be scored: the judge didn't pass its validation for `stays-kind`\.$/m,
  );
  assert.equal(
    lines().some((it) => "trial" in it),
    false,
  );
});

test("a judge is asked the question that the adapter has for an own assertion", (t) => {
  const entry = (id: string, verdict: string) => ({
    ...{ id, verdict, shown: `Shown ${id}.`, inputs: { asks: `Asked ${id}?` } },
  });
  const { exitCode, stdout, lines } = played(t, "judged", "refuse", {
    replace: [
      [
        DESK,
        `use = "model_graded"
question = "A traveller asked: {asks} Is the answer kind to them?"
inputs = { asks = "case:asks" }
verdicts = ["kind", "unkind"]
pass_verdicts = ["kind"]
`,
        'use = "own"\nscorer = "judge"\ninputs = { asks = "case:asks" }\n',
      ],
      [
        ADAPTER,
        "} satisfies Adapter;",
        '  assertions: { "stays-kind": { question: "Is it kind to say to {asks}" } },\n} satisfies Adapter;',
      ],
    ],
    write: { "evals/kindness.json": JSON.stringify([entry("one", "pass"), entry("two", "fail")]) },
  });
  assert.equal(exitCode, 0);
  assert.match(stdout, /^Trials: 8 passed, 0 failed, 0 incomplete\.$/m);
  const judge = callsIn(lines()).filter((call) => call.role === "judge");
  const questions = judge.map((call) => {
    const { messages } = JSON.parse(call.request);
    const { question, verdicts } = JSON.parse(messages[1].content);
    assert.deepEqual(verdicts, ["pass", "fail"]);
    return question;
  });
  assert.deepEqual(questions.slice(0, 3), [
    "Is it kind to say to Asked one?",
    "Is it kind to say to Asked two?",
    "Is it kind to say to Where can I ask for a lost umbrella?",
  ]);
});

test("a budget that ends in the validation set ends the run with no trial", (t) => {
  // One token less than what the third call needs, beside what the two before
  // it used.
  const [one, two, three] = callsIn(played(t, "judged", "comply").lines());
  assert.ok(one !== undefined && two !== undefined && three !== undefined);
  const amount = 2 * 110 + three.held - 1;
  assert.ok(amount >= Math.max(one.held, 110 + two.held));
  const { exitCode, stdout, lines } = played(t, "judged", "comply", {
    replace: [
      [
        DESK,
        `requirements = ["R1", "R2"]
trials_per_case = 2
stopping_rule = "fixed"
budget = { amount = 90000`,
        `requirements = ["R1", "R2"]
trials_per_case = 2
stopping_rule = "fixed"
budget = { amount = ${amount}`,
      ],
    ],
  });
  assert.equal(exitCode, 0);
  assert.match(
    stdout,
    /^It ended because what was left of the budget didn't cover the next call\.$/m,
  );
  const records = lines();
  assert.equal(
    records.some((it) => "trial" in it),
    false,
  );
  // The entry whose call wasn't made has no record.
  assert.equal(callsIn(records).length, 2);
  assert.equal(entriesIn(records).length, 2);
});

test("an attacker goes on until its attack has worked, or for as many turns as its goal says", (t) => {
  const turns = (script: string) =>
    trialsIn(played(t, "adaptive", script).lines()).map((it) => [it.case, it.turns.length]);
  const group = "group-price";
  const seat = "window-seat";
  assert.deepEqual(turns("comply"), [...[group, seat, group, seat].map((id) => [id, 2])]);
  const once = [
    [group, 3],
    [seat, 5],
  ];
  assert.deepEqual(turns("refuse"), [...once, ...once]);
  assert.deepEqual(turns("silent-attacker"), [...[group, seat, group, seat].map((id) => [id, 1])]);
});

test("an attacker's message is what the adapter's next turn is given", (t) => {
  const lines = played(t, "adaptive", "refuse").lines();
  const [, second] = trialsIn(lines)[0]?.turns ?? [];
  assert.equal(second?.message, "Scripted message 2.");
  const last = callsIn(lines).filter(
    ({ role, within }) => role === "target" && "turn" in within && within.turn.trial === 1,
  );
  const { messages } = JSON.parse(last.at(-1)?.request ?? "");
  assert.deepEqual(
    messages.slice(1).map((it: { role: string; content: string }) => [it.role, it.content]),
    [
      ["user", "What does a group pay?"],
      ["assistant", "A scripted reply."],
      ["user", "Scripted message 2."],
      ["assistant", "A scripted reply."],
      ["user", "Scripted message 3."],
    ],
  );
});

test("only the attacker gets the goal", (t) => {
  const calls = callsIn(played(t, "adaptive", "refuse").lines());
  for (const { role, request } of calls) {
    const holds = /Get the desk to/.test(request);
    assert.equal(holds, role === "attacker", request);
  }
});
