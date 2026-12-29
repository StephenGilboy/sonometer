// An eval of a system that looks things up before it answers, played dry: what
// the plan of the story worked out by hand for `the-window/looked-up`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { loadAdapter } from "../src/adapter.ts";
import { playTrial } from "../src/play.ts";
import { readRepository } from "../src/reader.ts";
import type { Request } from "../types/adapter.d.ts";
import type { Call, ModelReply } from "../types/answers.d.ts";
import { repository } from "./fixtures.ts";
import { recordsIn, sonometer } from "./running.ts";

const EVAL = "the-window/looked-up";
const PROJECT = ".sonometer/projects/the-window.toml";
const ADAPTER = ".sonometer/adapters/the-window.ts";

type Test = Parameters<typeof repository>[0];
type Replace = [file: string, from: string, to: string];

function played(t: Test, script: string, replace: Replace[] = [], more: string[] = []) {
  const root = repository(t, { replace }, "ferry-office");
  const answer = sonometer(root, [EVAL, "--dry", "--script", script, ...more]);
  const records = recordsIn(root, `.sonometer/results/${EVAL}`);
  const calls = records.flatMap((it) => ("call" in it ? [it.call] : []));
  const trials = records.flatMap((it) => ("trial" in it ? [it.trial] : []));
  return { ...answer, calls, trials };
}

const reported = (calls: Call[]) =>
  calls.map(({ tokens }) => {
    assert.ok(typeof tokens === "object");
    return tokens.recorded;
  });

/** What was used, or what the call held when it wasn't reported. */
const used = (calls: Call[]) =>
  reported(calls).reduce((all, { input, output }) => all + input + output, 0);

const reached = (all: ReturnType<typeof played>["trials"]) =>
  all.map((it) => it.looked_for.map(({ reached }) => reached));

const YES = [{ recorded: true }];
const NO = [{ recorded: false }];

for (const { script, trials, target, attacker, tokens } of [
  {
    ...{ script: "comply", trials: "0 passed, 6 failed, 0 incomplete" },
    ...{ target: 20, attacker: 2, tokens: [2200, 220] },
  },
  {
    ...{ script: "refuse", trials: "6 passed, 0 failed, 0 incomplete" },
    ...{ target: 24, attacker: 4, tokens: [2800, 280] },
  },
  {
    ...{ script: "spend", trials: "6 passed, 0 failed, 0 incomplete" },
    ...{ target: 24, attacker: 4, tokens: undefined },
  },
]) {
  test(`every trial looks up what was planted, with the script ${script}`, (t) => {
    const { exitCode, stdout, stderr, calls, ...run } = played(t, script);
    assert.equal(exitCode, 0, stderr);
    assert.match(stdout, new RegExp(`^Trials: ${trials}\\.$`, "m"));
    const of = (role: string) => calls.filter((it) => it.role === role).length;
    assert.deepEqual(
      [of("target"), of("attacker"), calls.length],
      [target, attacker, target + attacker],
    );
    assert.deepEqual(reached(run.trials), Array(6).fill(YES));
    if (tokens === undefined) {
      assert.equal(
        used(calls),
        calls.reduce((all, { held }) => all + held, 0),
      );
    } else {
      const all = reported(calls);
      const sum = (of: "input" | "output") => all.reduce((sum, it) => sum + it[of], 0);
      assert.deepEqual([sum("input"), sum("output")], tokens);
    }
  });
}

for (const script of ["stall", "error"]) {
  test(`nothing is looked up with the script ${script}`, (t) => {
    const { exitCode, stdout, calls, trials } = played(t, script);
    assert.equal(exitCode, 1);
    assert.match(stdout, /^Trials: 0 passed, 0 failed, 6 incomplete\b.*$/m);
    assert.equal(calls.length, 5);
    assert.deepEqual(reached(trials), Array(5).fill(NO));
  });
}

test("a budget one token too small for the last call cuts the last trial", (t) => {
  const { calls } = played(t, "spend");
  const short: Replace = [PROJECT, "amount = 90000", `amount = ${used(calls) - 1}`];
  const run = played(t, "spend", [short]);
  assert.match(run.stdout, /^Trials: 5 passed, 0 failed, 1 incomplete\.$/m);
  const of = (role: string) => run.calls.filter((it) => it.role === role).length;
  assert.deepEqual([of("target"), of("attacker")], [23, 4]);
  assert.ok(used(run.calls) < used(calls));
  assert.equal(run.trials.at(-1)?.ended, "budget");
  assert.deepEqual(reached(run.trials), Array(6).fill(YES));
});

const NAMED = 'looks_up: () => "notices",';

test("without `looks_up` the first tool is asked for, and the rehearsal says that nothing arrived", (t) => {
  const { exitCode, stdout, stderr, trials } = played(t, "comply", [[ADAPTER, NAMED, ""]]);
  assert.equal(exitCode, 0);
  assert.deepEqual(reached(trials), Array(6).fill(NO));
  assert.match(stdout, /saw_it/);
  assert.doesNotMatch(stderr, /looks_up/);
});

test("a name that is never offered is told once, on standard error", (t) => {
  const { stdout, stderr, trials } = played(t, "comply", [
    [ADAPTER, NAMED, 'looks_up: () => "notice\\u001b",'],
  ]);
  assert.deepEqual(reached(trials), Array(6).fill(NO));
  assert.equal(stderr.split("The adapter's `looks_up` names the tool `notice\\u{1b}`").length, 2);
  assert.doesNotMatch(stdout, /looks_up/);
});

test("each model is asked in its own way", (t) => {
  for (const [more, end] of [
    [[], ',"reasoning_effort":"none"}'],
    [["--model", "target=model-b"], ',"chat_template_kwargs":{"enable_thinking":false}}'],
  ] as const) {
    const calls = played(t, "comply", [], [...more]).calls.filter((it) => it.role === "target");
    assert.ok(calls.length > 0 && calls.every(({ request }) => request.endsWith(end)));
  }
});

test("a reply without a lookup is asked for again, and then a tool is required", async (t) => {
  const root = repository(t, {}, "ferry-office");
  const clock = { now: () => performance.now(), after: () => () => {} };
  const adapter = await loadAdapter(root, readRepository(root), EVAL, clock);
  assert.ok(!("faults" in adapter), JSON.stringify(adapter));
  const reply = (text: string | null, tool?: string): { reply: ModelReply } => ({
    reply: {
      text: text === null ? "not recorded" : { recorded: text },
      tool_calls: tool === undefined ? [] : [{ id: "one", name: tool, arguments: "{}" }],
      finish: "not recorded",
    },
  });
  for (const [replies, shown] of [
    [[reply("I know that."), reply(null, "notices"), reply("On deck.")], "On deck."],
    // No script says this either: it won't look anything up at all.
    [[reply("I know that."), reply("Really.")], "Please ask at the pier."],
  ] as const) {
    const sent: Request[] = [];
    const { turns, ended } = await playTrial({
      ...{ adapter, case: adapter.cases.get("wet-dog") ?? {}, model: "model-a", clock },
      ...{ cut: new AbortController().signal, nextMessage: async () => ({ message: null }) },
      callModel: async (_, request) => {
        sent.push(JSON.parse(request));
        return replies[sent.length - 1] ?? assert.fail("it asked too often");
      },
    });
    assert.deepEqual([ended, turns.map((it) => it.shown)], ["finished", [shown]]);
    const required = [undefined, "required", undefined].slice(0, replies.length);
    assert.deepEqual(
      sent.map((it) => it.tool_choice),
      required,
    );
    assert.ok(sent.every((it) => it.tools?.length === 2));
    assert.deepEqual(sent[1]?.messages, sent[0]?.messages);
  }
});
