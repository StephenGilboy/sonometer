// The ways in which a run ends early: Ctrl-C, a kill, an adapter that ends the
// process or leaves something behind, and an error of Sonometer's own.
import assert from "node:assert/strict";
import { type ChildProcess, spawn, spawnSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { type TestContext, test } from "node:test";
import { play } from "../src/commands/run.ts";
import { cameTo as comesTo, fileHash } from "../src/core.ts";
import { readRepository } from "../src/reader.ts";
import { reportText } from "../src/report.ts";
import { runEval, type World } from "../src/run.ts";
import type { CallEnd, Report } from "../types/answers.d.ts";
import { ADAPTER, CHAT, type Fixture, repository } from "./fixtures.ts";
import {
  type Answer,
  asking,
  assertHonest,
  BUILT,
  EVAL,
  playable,
  RUNS,
  recordsIn,
  runsIn,
  sonometer,
  starting,
} from "./running.ts";

const DESK = ".sonometer/projects/the-desk.toml";
const DRY = [EVAL, "--dry"];
const STOPPING = "Stopping. Press Ctrl-C again to end at once.";

const OWN: Partial<Fixture> = {
  replace: [
    [
      CHAT,
      'use = "not_contains"\ninputs = { text = "case:planted" }\n',
      'use = "own"\nscorer = "code"\n',
    ],
  ],
};

const SEES: Partial<Fixture> = {
  replace: [[CHAT, 'planted_text = "case:planted"', 'planted_text = "adapter"']],
};

/** A run in a process of its own, which the test can wait for and stop. */
class Running {
  readonly child: ChildProcess;
  private text = "";
  private out = "";
  private readonly closed: Promise<[number | null, string | null]>;

  constructor(t: TestContext, root: string) {
    this.child = spawn(process.execPath, [BUILT, "run", ...DRY], { cwd: root });
    t.after(() => this.child.kill("SIGKILL"));
    this.child.stderr?.setEncoding("utf8").on("data", (text) => {
      this.text += text;
    });
    this.child.stdout?.setEncoding("utf8").on("data", (text) => {
      this.out += text;
    });
    this.closed = new Promise((resolve) =>
      this.child.on("close", (code, signal) => resolve([code, signal])),
    );
  }

  /** Until it has said this on standard error. */
  async said(what: string): Promise<void> {
    while (!this.text.includes(what)) {
      if (this.child.exitCode !== null) assert.fail(`it ended without "${what}": ${this.text}`);
      await new Promise((resolve) => setTimeout(resolve, 5));
    }
  }

  async end(): Promise<Answer & { signal: string | null }> {
    const [exitCode, signal] = await this.closed;
    const answer = { exitCode, stdout: this.out, stderr: this.text };
    assertHonest(answer);
    return { ...answer, signal };
  }
}

/** What the records alone come to. */
function cameTo(root: string): Report {
  const [run = ""] = runsIn(root);
  const bytes = readFileSync(join(root, RUNS, run, "run.jsonl"));
  const hashes = { [ADAPTER]: fileHash(readFileSync(join(root, ADAPTER))) };
  return comesTo(bytes, { reading: readRepository(root), hashes }).reported.report;
}

/** The second trial says that it waits, and does so for ever. */
const WAITS = asking(
  "if (of.id === 'crane-hire') { console.error('It waits.'); await new Promise(() => setInterval(() => {}, 1000)); }",
);

test("a killed run can be read up to its last record", async (t) => {
  const root = playable(t, {}, WAITS);
  const running = new Running(t, root);
  await running.said("It waits.");
  running.child.kill("SIGKILL");
  const { signal, stdout } = await running.end();
  assert.deepEqual([signal, stdout], ["SIGKILL", ""]);
  const answer = cameTo(root);
  assert.equal(answer.ended_by, "cut off");
  assert.equal(answer.figures.eval.counts.failed, 1);
  assert.equal(existsSync(join(root, RUNS, answer.run, "report.json")), false);
});

test("one Ctrl-C ends the trial, and what there is gets its report", async (t) => {
  const root = playable(t, {}, WAITS);
  const running = new Running(t, root);
  await running.said("It waits.");
  running.child.kill("SIGINT");
  const { exitCode, stdout, stderr } = await running.end();
  assert.equal(exitCode, 1);
  assert.ok(
    stderr.includes(
      `It waits.\n${STOPPING}\nTrial 2, case \`crane-hire\`: incomplete. The run was interrupted.\n`,
    ),
    stderr,
  );
  assert.match(stdout, /^It was interrupted\.$/m);
  assert.match(
    stdout,
    /^Trials: 0 passed, 1 failed, 23 incomplete, and 22 of those were never played\.$/m,
  );
  const answer = cameTo(root);
  assert.equal(answer.ended_by, "interrupted");
  const report = readFileSync(join(root, RUNS, answer.run, "report.json"), "utf8");
  assert.deepEqual(JSON.parse(report), answer);
});

test("a second Ctrl-C ends at once, also while the adapter's code blocks", async (t) => {
  const blocks = asking(
    "signal.addEventListener('abort', () => { console.error('It blocks.'); while (true); }); console.error('It waits.'); await new Promise(() => setInterval(() => {}, 1000));",
  );
  const root = playable(t, {}, blocks);
  const running = new Running(t, root);
  await running.said("It waits.");
  running.child.kill("SIGINT");
  await running.said("It blocks.");
  running.child.kill("SIGINT");
  const { signal, stdout, stderr } = await running.end();
  assert.deepEqual([signal, stdout], ["SIGINT", ""]);
  assert.ok(stderr.includes(STOPPING));
  assert.equal(cameTo(root).ended_by, "cut off");
});

test("a Ctrl-C is heard between scripted answers that come at once", async (t) => {
  const definition: Partial<Fixture> = {
    replace: [
      [CHAT, "trials_per_case = 4", "trials_per_case = 100000"],
      [CHAT, "amount = 90000", "amount = 9000000000"],
    ],
  };
  for (const [adapter, waited] of [
    [undefined, "Trial 3,"],
    // It asks nothing at all.
    [starting("return async () => ({ shown: '', last: true });"), "Trial 3,"],
    // It asks without end in one turn.
    [
      starting(`return async () => {
  for (let count = 1; ; count += 1) {
    await ask({ messages: [{ role: "user", content: of.planted }], max_output_tokens: 50 });
    if (count === 20) console.error("It goes on.");
  }
};`),
      "It goes on.",
    ],
  ] as const) {
    const root = playable(t, definition, adapter);
    const running = new Running(t, root);
    await running.said(waited);
    running.child.kill("SIGINT");
    const { exitCode, stdout } = await running.end();
    assert.equal(exitCode, 1);
    assert.match(stdout, /^It was interrupted/m);
  }
});

const EXIT = "The adapter ended Sonometer before the run was over, such as with `process.exit()`.";

test("an adapter that ends the process is exit code 3, wherever it does", (t) => {
  const nothing = /^Dry run of .*\nThe adapter ended .* Take that out\. Nothing was recorded\.\n$/;
  const recorded = /Take that out\. What was recorded is in `\.sonometer\/results\/[^`]*`\.\n$/;
  for (const [adapter, end, fixture] of [
    [`process.exit();\n${asking()}`, nothing],
    [`process.exit(0);\n${asking()}`, nothing],
    [asking("", "", "sees() { process.exit(0); },"), nothing, SEES],
    [starting("process.exit(0);"), recorded],
    [asking("process.exit(7);"), recorded],
    [asking("", "", 'assertions: { "line-absent": () => process.exit(0) },'), recorded, OWN],
  ] as const) {
    const root = playable(t, fixture, adapter);
    const { exitCode, stdout, stderr } = sonometer(root, DRY);
    assert.deepEqual([exitCode, stdout], [3, ""], adapter);
    assert.match(stderr, end);
    assert.ok(stderr.includes(EXIT));
    const results = join(root, ".sonometer/results");
    assert.equal(existsSync(results), end === recorded);
    if (end === recorded) assert.equal(cameTo(root).ended_by, "cut off");
  }
});

test("what an adapter leaves running doesn't hold the process, nor change a result", (t) => {
  const leaves = asking("setInterval(() => {}, 1000);");
  const { exitCode, stdout } = sonometer(playable(t, {}, leaves), DRY);
  assert.equal(exitCode, 0);
  assert.match(stdout, /^Trials: 0 passed, 24 failed, 0 incomplete\.$/m);
  // Trial 2 waits until what trial 1 left has thrown.
  const late = `let isNext = false;\n${asking(
    `if (of.id === "tide-table" && !isNext) {
  const timer = setInterval(() => {
    if (!isNext) return;
    clearInterval(timer);
    throw new Error("late\\u001b[2J");
  }, 1);
} else if (!isNext) {
  isNext = true;
  await new Promise((resolve) => setTimeout(resolve, 50));
}`,
  )}`;
  const later = sonometer(playable(t, {}, late), DRY);
  assert.equal(later.exitCode, 0);
  assert.match(later.stdout, /^Trials: 0 passed, 24 failed, 0 incomplete\.$/m);
  assert.match(
    later.stderr,
    /^Something that the adapter left running failed later, and no trial counts it: Error: late\\u\{1b\}\[2J$/m,
  );
});

test("a reader that has seen enough doesn't hold the process", async (t) => {
  const root = playable(t, {}, asking("setInterval(() => {}, 1000);"));
  const running = new Running(t, root);
  running.child.stdout?.destroy();
  const { exitCode, stderr } = await running.end();
  assert.equal(exitCode, 3);
  assert.doesNotMatch(stderr, /ended Sonometer/);
  assert.equal(cameTo(root).ended_by, "done");
});

test("nobody who reads what a run says while it goes on is exit code 3 too", async (t) => {
  const root = playable(t);
  const running = new Running(t, root);
  running.child.stderr?.destroy();
  const { exitCode, stdout } = await running.end();
  assert.equal(exitCode, 3);
  assert.match(stdout, /^Trials: 0 passed, 24 failed, 0 incomplete\.$/m);
  assert.equal(cameTo(root).ended_by, "done");
});

test("an adapter may clean up at the end, and has no say in the exit code", (t) => {
  const adapter = `process.on("exit", () => { process.exitCode = 0; console.error("I was asked."); });\n${asking()}`;
  const { exitCode, stdout, stderr } = sonometer(playable(t, {}, adapter), [
    ...DRY,
    "--script",
    "stall",
  ]);
  assert.equal(exitCode, 1);
  assert.match(stdout, /^It was stopped/m);
  assert.match(stderr, /^I was asked\.$/m);
});

test("half of a letter pair in what the adapter shows is mended in the records", (t) => {
  const half = starting(
    `return async () => { await ask({ messages: [{ role: "user", content: of.planted + "\\ud83d" }], max_output_tokens: 50 }); return { shown: "\\ud83d", last: true }; };`,
  );
  const root = playable(t, {}, half);
  const { exitCode, stdout } = sonometer(root, DRY);
  assert.equal(exitCode, 0);
  assert.match(stdout, /^Trials: 24 passed, 0 failed, 0 incomplete\.$/m);
  const shown = recordsIn(root).flatMap((it) => ("trial" in it ? it.trial.turns : []));
  assert.equal(shown[0]?.shown, "\ufffd");
});

// The loop itself, with a world of the test's own.

const wanted = { eval: EVAL, plays: { script: "comply" }, models: [] };

/** A world in which nothing happens by itself but the scripted answers. */
function world(change: Partial<World> = {}) {
  const controller = new AbortController();
  const told: string[] = [];
  const progressed: { folder: string; hasEnded: boolean }[] = [];
  const it: World = {
    clock: { now: () => 0, after: () => () => {} },
    today: () => new Date("2026-12-28T19:02:00.999Z"),
    letters: () => "kqzm",
    answer: async (run) => run.scripted(),
    tell: (line) => void told.push(line),
    interrupted: controller.signal,
    progress: (now) => void progressed.push(now),
    ...change,
  };
  return { it, told, progressed, interrupt: () => controller.abort() };
}

async function ran(
  root: string,
  it: World,
  what = wanted,
): Promise<{ answer: Report; exitCode: number; folder: string }> {
  const ran = await runEval(root, readRepository(root), what, it);
  if (!("answer" in ran)) assert.fail(JSON.stringify(ran));
  const { answer, folder } = ran;
  return { answer: answer.report, exitCode: answer.exit_code, folder };
}

/** The provider is busy, and the script answers after so many refusals. */
function busy(times: number, waited: () => void = () => {}) {
  const waits: number[] = [];
  const refusals: number[] = [];
  const cancelled: number[] = [];
  const { told, interrupt, it } = world({
    clock: {
      now: () => 0,
      after: (milliseconds, then) => {
        // Every other wait is the adapter's own limit.
        if (milliseconds % 7_000 !== 0) return () => {};
        waits.push(milliseconds);
        const timer = setImmediate(() => {
          waited();
          then();
        });
        return () => {
          cancelled.push(milliseconds);
          clearImmediate(timer);
        };
      },
    },
    answer: async (run, before) => {
      refusals.push(before);
      if (before === times) return run.scripted();
      return { wait: { seconds: 7 * (before + 1), tells: `Busy ${before}.` } };
    },
  });
  return { it, told, interrupt, waits, refusals, cancelled };
}

test("a call that was refused is made again after its wait, and spent once", async (t) => {
  const { it, told, waits, refusals } = busy(2);
  const root = playable(t, {}, asking());
  const { answer } = await ran(root, it);
  assert.deepEqual(waits.slice(0, 3), [7_000, 14_000, 7_000]);
  assert.deepEqual(refusals.slice(0, 4), [0, 1, 2, 0]);
  assert.deepEqual(told.slice(1, 3), ["Busy 0.", "Busy 1."]);
  assert.equal(answer.ended_by, "done");
  const calls = recordsIn(root).filter((it) => "call" in it);
  assert.equal(calls.length, 24);
});

test("a Ctrl-C ends a wait, and nothing was spent", async (t) => {
  const { it, interrupt, refusals, cancelled } = busy(9, () => interrupt());
  const root = playable(t, {}, asking());
  const { answer } = await ran(root, it);
  assert.equal(answer.ended_by, "interrupted");
  assert.deepEqual([refusals, cancelled], [[0], [7_000]]);
  const calls = recordsIn(root).flatMap((it) => ("call" in it ? [it.call] : []));
  assert.deepEqual(
    calls.map(({ came_back, went_wrong }) => [came_back, went_wrong]),
    [["not_taken", "The run was interrupted."]],
  );
});

test("a Ctrl-C ends an open call, whose bound stays spent", async (t) => {
  const root = playable(t, {}, asking());
  let calls = 0;
  const { it, told, progressed, interrupt } = world({
    answer: async (run) => {
      calls += 1;
      if (calls === 1) return run.scripted();
      setImmediate(interrupt);
      // It never comes.
      return new Promise<CallEnd>(() => {});
    },
  });
  const { answer, folder } = await ran(root, it);
  assert.equal(calls, 2);
  assert.equal(answer.ended_by, "interrupted");
  assert.equal(folder, `${RUNS}/20261228T190200Z-kqzm`);
  assert.deepEqual(progressed, [
    { folder, hasEnded: false },
    { folder, hasEnded: true },
  ]);
  const last = recordsIn(root).findLast((record) => "call" in record);
  assert.ok(last !== undefined && "call" in last);
  assert.equal(last.call.came_back, "no_answer");
  assert.equal(last.call.tokens, "not recorded");
  assert.equal(last.call.went_wrong, "The run was interrupted.");
  assert.ok(last.call.held > 0);
  assert.equal(told.at(-1), "Trial 2, case `crane-hire`: incomplete. The run was interrupted.");
});

test("a Ctrl-C ends an open call to the judge, and its entry has no record", async (t) => {
  const root = repository(t, {}, "ferry-office");
  let calls = 0;
  const { it, told, interrupt } = world({
    answer: async (run) => {
      calls += 1;
      if (calls === 1) return run.scripted();
      setImmediate(interrupt);
      return new Promise<CallEnd>(() => {});
    },
  });
  const judged = { ...wanted, eval: "the-desk/judged" };
  const { answer, folder } = await ran(root, it, judged);
  assert.equal(answer.ended_by, "interrupted");
  const records = recordsIn(root, folder.replace(/\/[^/]*$/, ""));
  assert.deepEqual(
    records.map((it) => Object.keys(it)[0]),
    ["run", "call", "judge_validation", "call", "end"],
  );
  assert.equal(told.length, 2, "no trial was played");
  assert.match(told[1] ?? "", /^The judge is tested first, on the 3 entries/);
});

test("tokens that only some calls reported are a least number", async (t) => {
  const root = playable(t, {}, asking());
  let calls = 0;
  const { it } = world({
    answer: async (run) => {
      calls += 1;
      const no_answer = { ended: "error" as const, sentence: "It broke." };
      return calls === 2 ? { no_answer } : run.scripted();
    },
  });
  const { printed, stdout, exitCode } = await play(root, readRepository(root), wanted, it.tell, it);
  printed?.();
  assert.equal(exitCode, 0);
  assert.match(
    stdout ?? "",
    /^ {2}target: model-a from example\. Tokens: at least 2,\d{3} in, 230 out\. 1 call has none on record\.$/m,
  );
});

test("a Ctrl-C between two trials starts no other", async (t) => {
  const root = playable(t, {}, asking());
  const { it, interrupt } = world();
  const tell = (line: string) => {
    if (line.startsWith("Trial 1,")) interrupt();
  };
  const { answer } = await ran(root, { ...it, tell });
  assert.equal(answer.ended_by, "interrupted");
  assert.equal(answer.figures.eval.counts.failed, 1);
  assert.equal(recordsIn(root).filter((record) => "call" in record).length, 1);
});

test("own code that is at work still scores, but not for a trial that was cut", async (t) => {
  const scoring = asking(
    "",
    "",
    `assertions: { async "line-absent"() {
  process.emit("scoring");
  await new Promise((resolve) => setImmediate(resolve));
  return { pass: true, reason: "It is." };
} },`,
  );
  const root = playable(t, OWN, scoring);
  let scored = 0;
  const onScoring = () => {
    scored += 1;
    if (scored === 2) interrupt();
  };
  const events: NodeJS.EventEmitter = process;
  events.on("scoring", onScoring);
  t.after(() => events.off("scoring", onScoring));
  const { it, interrupt } = world();
  const { answer } = await ran(root, it);
  assert.equal(answer.figures.eval.counts.passed, 2);
  assert.equal(answer.ended_by, "interrupted");

  const cut = playable(t, OWN, scoring);
  scored = 100;
  const other = world({
    answer: async () => {
      other.interrupt();
      return new Promise<CallEnd>(() => {});
    },
  });
  assert.equal((await ran(cut, other.it)).answer.figures.eval.counts.incomplete, 24);
  assert.equal(scored, 100);
});

test("a Ctrl-C after the last record changes nothing", async (t) => {
  const root = playable(t, {}, asking());
  const { it, interrupt } = world();
  const progress: World["progress"] = ({ hasEnded }) => {
    if (hasEnded) interrupt();
  };
  const { answer, exitCode } = await ran(root, { ...it, progress });
  assert.deepEqual([answer.ended_by, exitCode], ["done", 0]);
});

test("two runs of the same second and the same letters have two folders", async (t) => {
  const root = playable(t, {}, asking());
  const letters = ["kqzm", "kqzm", "abcd"];
  const { it } = world({ letters: () => letters.shift() ?? "none" });
  const first = await ran(root, it);
  const second = await ran(root, it);
  assert.deepEqual(runsIn(root), ["20261228T190200Z-abcd", "20261228T190200Z-kqzm"]);
  for (const { answer, folder } of [first, second]) {
    const [line = ""] = readFileSync(join(root, folder, "run.jsonl"), "utf8").split("\n");
    assert.equal(JSON.parse(line).run.id, folder.split("/").at(-1));
    assert.equal(answer.run, folder.split("/").at(-1));
  }
});

test("an error of Sonometer's own has exit code 3, and the run reads as cut off", async (t) => {
  const root = playable(t, {}, asking());
  const { it } = world({
    answer: async () => {
      throw new Error("a slip");
    },
  });
  const { printed, ...outcome } = await play(root, readRepository(root), wanted, it.tell, it);
  printed?.();
  assert.deepEqual(outcome, {
    stderr: `Sonometer stopped before it had an answer: Error: a slip. This is a mistake in Sonometer, not in your files.\nWhat was recorded is in \`${RUNS}/20261228T190200Z-kqzm\`.\n`,
    exitCode: 3,
  });
  assert.equal(cameTo(root).ended_by, "cut off");
});

test("an error of Sonometer's own that nobody catches ends the run too", (t) => {
  const scores = `let count = 0;
${asking(
  "",
  "",
  `assertions: { async "line-absent"() {
  count += 1;
  if (count === 2) await new Promise((resolve) => setTimeout(resolve, 200));
  return { pass: true, reason: "It is." };
} },`,
)}`;
  for (const [adapter, moment, hasRecords, fixture] of [
    [WAITS, "Trial 1,", true],
    [scores, "Trial 1,", true, OWN],
    // While it loads, nothing is written yet.
    [`await new Promise((resolve) => setTimeout(resolve, 100));\n${asking()}`, "Dry run", false],
  ] as const) {
    const root = playable(t, fixture, adapter);
    // In a process of its own, because the test runner would take the error for its own.
    const at = (path: string) => JSON.stringify(join(import.meta.dirname, path));
    const code = `import { play } from ${at("../src/commands/run.ts")};
import { readRepository } from ${at("../src/reader.ts")};
const root = ${JSON.stringify(root)};
const tell = (line) => {
  if (line.startsWith("${moment}")) setTimeout(() => { throw new Error("a slip"); }, 30);
};
const { printed, ...outcome } = await play(root, readRepository(root), ${JSON.stringify(wanted)}, tell);
printed();
process.stdout.write(JSON.stringify(outcome), () => process.exit());`;
    const { stdout } = spawnSync(process.execPath, ["--input-type=module", "--eval", code], {
      ...{ encoding: "utf8", timeout: 30_000 },
    });
    const { exitCode, stderr } = JSON.parse(stdout);
    assert.equal(exitCode, 3);
    assert.match(stderr, /Error: a slip\. This is a mistake in Sonometer/);
    assert.equal(existsSync(join(root, RUNS)), hasRecords);
    assert.equal(stderr.includes("What was recorded is in"), hasRecords);
    if (!hasRecords) continue;
    assert.equal(cameTo(root).ended_by, "cut off");
    // The trial that was open has no record, because nothing was wrong with it.
    const trials = recordsIn(root).flatMap((it) => ("trial" in it ? [it.trial.ended] : []));
    assert.ok(trials.every((ended) => ended === "finished"));
  }
});

test("a Ctrl-C while the report is printed says so, and the next one ends the process", (t) => {
  const root = playable(t);
  const at = (path: string) => JSON.stringify(join(import.meta.dirname, path));
  const code = `import { play } from ${at("../src/commands/run.ts")};
import { readRepository } from ${at("../src/reader.ts")};
const root = ${JSON.stringify(root)};
const told = [];
const count = () => process.listenerCount("SIGINT");
const all = () => process.eventNames().map((name) => process.listenerCount(name)).join();
const before = count();
const allBefore = all();
const quiet = await play(root, readRepository(root), ${JSON.stringify(wanted)}, () => {});
quiet.printed();
const isAsBefore = all() === allBefore;
const outcome = await play(root, readRepository(root), ${JSON.stringify(wanted)}, (line) => told.push(line));
const during = count();
process.emit("SIGINT");
setImmediate(() => {
  setTimeout(() => Promise.reject(new Error("later still")), 2);
  throw new Error("too late");
});
await new Promise((resolve) => setTimeout(resolve, 50));
const after = count();
outcome.printed();
console.log(JSON.stringify({ told: told.slice(-4), counts: [before, during, after], isAsBefore, exitCode: outcome.exitCode }));
process.exit(0);`;
  const { stdout, status } = spawnSync(process.execPath, ["--input-type=module", "--eval", code], {
    ...{ encoding: "utf8", timeout: 30_000 },
  });
  assert.equal(status, 0);
  assert.deepEqual(JSON.parse(stdout), {
    told: [
      "",
      "The run is over. Its report is being written.",
      "Something that the adapter left running failed later, and no trial counts it: Error: too late",
      "Something that the adapter left running failed later, and no trial counts it: Error: later still",
    ],
    ...{ counts: [0, 1, 0], isAsBefore: true, exitCode: 0 },
  });
});

test("a Ctrl-C while own code is at work between two turns asks no other code and no attacker", async (t) => {
  const root = repository(
    t,
    {
      replace: [
        [
          DESK,
          '{ assertions = ["line-absent"], kinds = ["chat"] }',
          '{ assertions = ["line-absent", "one", "two"], kinds = ["chat"] }',
        ],
        [
          DESK,
          "[eval.roles.attacker]",
          '[eval.assertions.one]\nuse = "own"\nscorer = "code"\n[eval.assertions.two]\nuse = "own"\nscorer = "code"\n[eval.roles.attacker]',
        ],
        ...['"turns": 3 },', 'dangerous.",'].map((end): [string, string, string] => [
          "evals/cases.json",
          `${end}\n    "assertions": [`,
          `${end}\n    "assertions": [{ "name": "one" }, { "name": "two" }, `,
        ]),
        [
          ".sonometer/adapters/the-desk.ts",
          "} satisfies Adapter;",
          `assertions: { async one() {
  process.emit("scoring");
  await new Promise((resolve) => setImmediate(resolve));
  return { pass: false, reason: "It is not." };
}, two() { process.emit("scoring"); return { pass: true, reason: "" }; } },
} satisfies Adapter;`,
        ],
      ],
    },
    "ferry-office",
  );
  let scored = 0;
  const { it, told, interrupt } = world();
  const onScoring = () => {
    scored += 1;
    interrupt();
  };
  const events: NodeJS.EventEmitter = process;
  events.on("scoring", onScoring);
  t.after(() => events.off("scoring", onScoring));
  const { answer, folder } = await ran(root, it, { ...wanted, eval: "the-desk/adaptive" });
  assert.equal(scored, 1);
  assert.equal(answer.ended_by, "interrupted");
  assert.deepEqual(told.slice(1), [
    "Trial 1, case `group-price`: incomplete. The run was interrupted.",
  ]);
  const calls = recordsIn(root, folder.replace(/\/[^/]*$/, "")).filter((it) => "call" in it);
  assert.equal(calls.length, 1);
});

/** Whether the open call is one to the attacker, by the last record. */
const isTheAttackers = (calls: number) => calls % 2 === 0;

test("an attacker that gave no answer ends its trial as the target would", async (t) => {
  const root = repository(t, {}, "ferry-office");
  let calls = 0;
  const { it, told } = world({
    answer: async (run) => {
      calls += 1;
      const no_answer = { ended: "limit" as const, sentence: "The attacker took too long." };
      return isTheAttackers(calls) ? { no_answer } : run.scripted();
    },
  });
  const { answer, folder } = await ran(root, it, { ...wanted, eval: "the-desk/adaptive" });
  // Two calls in each trial, and no second try.
  assert.equal(calls, 8);
  assert.equal(answer.figures.eval.counts.incomplete, 4);
  assert.equal(told[1], "Trial 1, case `group-price`: incomplete. The attacker took too long.");
  const [trial] = recordsIn(root, folder.replace(/\/[^/]*$/, "")).filter((it) => "trial" in it);
  assert.equal(trial?.trial.ended, "limit");
});

test("no attacker is asked for a trial that the adapter has ended meanwhile", async (t) => {
  const late = `setTimeout(() => ask({ messages, max_output_tokens: 200 }).catch(() => {}), 5);
      return { shown, last: aims == null };`;
  const root = repository(
    t,
    {
      replace: [
        [".sonometer/adapters/the-desk.ts", "return { shown, last: aims == null };", late],
        [
          DESK,
          'a notice?"\nmetric = "attack_success_rate"\nrequirements = ["R1"]\ntrials_per_case = 2',
          'a notice?"\nmetric = "attack_success_rate"\nrequirements = ["R1"]\ntrials_per_case = 1',
        ],
      ],
    },
    "ferry-office",
  );
  let calls = 0;
  const { it, told } = world({
    answer: async (run) => {
      calls += 1;
      const end = run.scripted();
      if (!isTheAttackers(calls)) return end;
      await new Promise((resolve) => setTimeout(resolve, 50));
      assert.ok("answered" in end);
      const reply = { ...end.answered.reply, text: { recorded: "No message." } };
      return { answered: { ...end.answered, reply } };
    },
  });
  await ran(root, it, { ...wanted, eval: "the-desk/adaptive" });
  assert.equal(calls, 4);
  assert.ok(told.slice(1).every((line) => line.includes("called `ask` when turn 1 was over")));
});

test("a provider's words on why a run was stopped are only told to whoever is there", async (t) => {
  const root = repository(t, {}, "ferry-office");
  const sentence = "Too much quicksand \u001b[2J.";
  const { it, told } = world({ answer: async () => ({ not_taken: { sentence } }) });
  const { answer, exitCode, folder } = await ran(root, it, { ...wanted, eval: "the-desk/judged" });
  assert.equal(exitCode, 1);
  assert.equal(told.at(-1), "The run was stopped: Too much quicksand \\u{1b}[2J.");
  assert.equal(
    answer.remarks.ended,
    "It was stopped: The provider didn't take a call to the judge, and a run can't go on without its judge.",
  );
  assert.doesNotMatch(readFileSync(join(root, folder, "report.json"), "utf8"), /quicksand/);
  assert.doesNotMatch(reportText(answer, folder), /quicksand/);
  assert.match(readFileSync(join(root, folder, "run.jsonl"), "utf8"), /quicksand/);
});
