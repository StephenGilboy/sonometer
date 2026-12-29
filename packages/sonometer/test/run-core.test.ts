// A run as the core tells it, step by step, and what crosses on the way.
import assert from "node:assert/strict";
import { test } from "node:test";
import { comesTo, fileHash, lookedFor, mayStart, Run } from "../src/core.ts";
import { readRepository } from "../src/reader.ts";
import type { BeginRun, CallEnd, Record } from "../types/answers.d.ts";
import { repository } from "./fixtures.ts";

const ADAPTER = ".sonometer/adapters/the-chat.ts";
const NOW = "2026-12-28T19:07:00Z";
const PLANTED = "The lighthouse sells umbrellas.";
/** The first half of a letter pair, on its own. */
const HALF = "\ud83d";

function asked(root: string): BeginRun {
  return {
    reading: readRepository(root),
    wanted: { eval: "the-chat/planted-text", script: "comply", models: [] },
    started: {
      ...{ run: "20261228T190200Z-kqzm", at: "2026-12-28T19:02:00Z", commit: "not recorded" },
      ...{ adapter_files: [], hashes: { [ADAPTER]: fileHash(Buffer.from("the adapter")) } },
      texts: { by_case: { "tide-table": PLANTED }, stay_out_of_controls: true },
      questions: {},
    },
  };
}

function begun(of: BeginRun): { run: Run; line: string } {
  const run = new Run();
  const begun = run.start(of);
  if ("refused" in begun) assert.fail(begun.refused.join("\n"));
  return { run, line: begun.line };
}

const request = (text: string) =>
  JSON.stringify({ messages: [{ role: "user", content: text }], max_output_tokens: 20 });

const recordIn = (line: string): Record => JSON.parse(line);

test("a run says what to do, and its lines come to an answer", (t) => {
  const of = asked(repository(t));
  assert.deepEqual(mayStart(of), { ready: { results: ".sonometer/results" } });
  const { run, line } = begun(of);
  const lines = [line];
  assert.deepEqual(run.next(NOW), { play: { case: "tide-table", adaptive: null, before: null } });
  assert.equal(run.open({ turn: 1, request: request(PLANTED) }), null);
  const closed = run.close(run.scripted());
  assert.ok("reply" in closed.gave);
  assert.deepEqual(closed.gave.reply.text, { recorded: PLANTED });
  const turns = [{ message: null, shown: PLANTED }];
  lines.push(closed.line, run.played({ turns, ended: "finished", reason: "It was over." }));
  const score = run.next(NOW);
  assert.ok(typeof score === "object" && "write" in score);
  lines.push(score.write.line);
  const cut = { ended: "interrupted", reason: "The run was interrupted." };
  assert.deepEqual(run.interrupt(), cut);
  const end = run.next(NOW);
  assert.ok(typeof end === "object" && "end" in end);
  assert.deepEqual(end.end.before, {
    ...{ number: 1, what: "case", case: "tide-table", came_to: "fail" },
  });
  lines.push(end.end.line);
  assert.equal(run.next(NOW), "ended");

  const { root } = of.reading;
  const answer = comesTo(Buffer.from(lines.join("")), root);
  assert.ok("answer" in answer);
  assert.equal(answer.answer.run, of.started.run);
  assert.equal(answer.answer.figures.eval.counts.failed, 1);
  assert.equal(answer.answer.exit_code, 1);
  // The prices come from the definitions.
  assert.match(answer.answer.remarks.join(" "), /These tokens would cost \$0\.0000491 /);
  assert.deepEqual(comesTo(Buffer.from("{}\n"), root), {
    refused: "Line 1 of the records is damaged, so the run can't be read.",
  });
});

test("a reply is mended once, for whoever asked and for the record", (t) => {
  const { run } = begun(asked(repository(t)));
  run.next(NOW);
  run.open({ turn: 1, request: request(PLANTED) });
  const end: CallEnd = {
    answered: {
      model: "not recorded",
      reply: {
        text: { recorded: `cut ${HALF}` },
        tool_calls: [{ id: "1", name: "look", arguments: HALF }],
        finish: "not recorded",
      },
      tokens: { input: 3, output: 1, total: null, cached_input: null },
    },
  };
  const { line, gave } = run.close(end);
  assert.ok("reply" in gave);
  assert.deepEqual(gave.reply.text, { recorded: "cut \ufffd" });
  assert.equal(gave.reply.tool_calls[0]?.arguments, "\ufffd");
  const record = recordIn(line);
  assert.ok("call" in record);
  assert.deepEqual(record.call.reply, { recorded: gave.reply });
  const turns = [{ message: null, shown: `cut ${HALF}` }];
  const trial = recordIn(run.played({ turns, ended: "error", reason: `It threw ${HALF}.` }));
  assert.ok("trial" in trial);
  assert.equal(trial.trial.reason, "It threw \ufffd.");
});

test("a text is looked for in calls with half of a letter pair", (t) => {
  const { run } = begun(asked(repository(t)));
  run.next(NOW);
  run.open({ turn: 1, request: request(PLANTED) });
  const record = recordIn(run.close(run.scripted()).line);
  assert.ok("call" in record);
  const reply = { text: { recorded: HALF }, tool_calls: [], finish: "not recorded" as const };
  const looked = lookedFor({
    texts: { by_case: { "tide-table": PLANTED }, stay_out_of_controls: true },
    ...{ played_for: "eval", scored_for: ["tide-table"] },
    calls: [{ ...record.call, reply: { recorded: reply } }],
  });
  assert.deepEqual(looked, [{ case: "tide-table", text: PLANTED, reached: { recorded: true } }]);
});

test("a run that can't start gives its reasons, and may be asked again", (t) => {
  const of = asked(repository(t));
  const run = new Run();
  const refused = run.start({ ...of, started: { ...of.started, hashes: {} } });
  assert.deepEqual(refused, {
    refused: ["`the-chat/planted-text` can't run, because this part of it can't be read: adapter."],
  });
  assert.throws(() => run.next(NOW), /none under way/);
  for (const id of ["one", "two"]) {
    const begun = run.start({ ...of, started: { ...of.started, run: id } });
    assert.ok("line" in begun);
    assert.ok(begun.line.includes(`"id":"${id}"`));
  }
  assert.deepEqual(run.next(NOW), { play: { case: "tide-table", adaptive: null, before: null } });
});

test("a step out of its place throws, and the run is over", (t) => {
  const { run } = begun(asked(repository(t)));
  assert.throws(() => run.scored(true), { message: "No score was asked for." });
  assert.throws(() => run.next(NOW), /none under way/);
  assert.throws(() => new Run().scripted(), /none under way/);
});
