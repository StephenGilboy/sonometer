// An assertion that the adapter's own code scores.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { LoadedAdapter, Own } from "../src/adapter.ts";
import type { Clock } from "../src/errors.ts";
import { scoreOwn, type ToScore } from "../src/score.ts";
import { cuts } from "./cut.ts";
import { assertPlain } from "./terms.ts";

const request = { messages: [{ role: "user" as const, content: "Hello" }], max_output_tokens: 9 };
const reply = { text: "Good day.", tool_calls: [], finish: null };
const turns = [
  { message: null, shown: "Good day.", calls: [{ request, reply }] },
  { message: "Go on.", shown: "See page 4.", calls: [] },
];

function clock(isOver = false): Clock {
  return {
    now: () => 0,
    after(milliseconds, then) {
      assert.equal(milliseconds, 120_000);
      if (isOver) setImmediate(then);
      return () => {};
    },
  };
}

const asked = (own: Own, over: Partial<ToScore> = {}): ToScore => ({
  adapter: {
    ...{ start: () => assert.fail("it started"), made: {} },
    ...{ assertions: new Map([["names-a-page", own]]), cases: new Map(), parameters: {} },
    ...{ texts: { by_case: {}, stay_out_of_controls: true, tools: {} }, files: [], hashes: {} },
    ...{ seconds: 120, turns: 50 },
  } satisfies LoadedAdapter,
  ...{ name: "names-a-page", case: { id: "tide-table" }, assertion: { page: 4 } },
  ...{ turns, last: true, clock: clock(), ...over },
});

test("the code sees the case, the assertion and each turn, and its verdict is kept", async () => {
  let given: unknown;
  const own: Own = async (of) => {
    given = structuredClone(of);
    const pass = of.turns.some(({ shown }) => shown.includes(`page ${of.assertion.page}`));
    return { pass, reason: "Page 4 is there.\ud83d" };
  };
  assert.deepEqual(await scoreOwn(asked(own)), {
    ...{ passed: true, reason: "Page 4 is there.\ufffd" },
  });
  assert.deepEqual(given, {
    ...{ case: { id: "tide-table" }, assertion: { page: 4 }, last: true },
    turns: [
      { shown: "Good day.", calls: [{ request, reply }] },
      { shown: "See page 4.", calls: [] },
    ],
  });
  assert.equal((await scoreOwn(asked(own, { assertion: { page: 5 } }))).passed, false);
});

test("what the code changes is only its own copy", async () => {
  const before = structuredClone(turns);
  const of = { id: "tide-table" };
  const own: Own = (it) => {
    it.case.id = "changed";
    it.turns[0]?.calls.pop();
    it.turns.pop();
    return { pass: true, reason: "" };
  };
  assert.equal((await scoreOwn(asked(own, { case: of }))).passed, true);
  assert.deepEqual([turns, of.id], [before, "tide-table"]);
});

test("code that gives no verdict leaves none, and it says why", async () => {
  const nothing =
    "it returned something else than `{ pass, reason }`, with true or false and a text";
  const without: [own: () => unknown, why: string, isOver?: boolean][] = [
    [() => undefined, "it returned nothing, also after the last turn"],
    [() => null, nothing],
    [() => true, nothing],
    [() => ({ pass: "yes", reason: "" }), nothing],
    [() => ({ pass: true }), nothing],
    [
      () => {
        throw new Error("no page\nand more");
      },
      "it threw an error: `Error: no page`",
    ],
    [
      () => ({
        get pass() {
          throw new Error("later");
        },
      }),
      "it threw an error: `Error: later`",
    ],
    [() => new Promise(() => {}), "it was not done after 120 seconds", true],
  ];
  for (const [own, why, isOver] of without) {
    const { passed, reason } = await scoreOwn(asked(own as Own, { clock: clock(isOver) }));
    assert.equal(passed, null);
    assert.equal(reason, `The adapter's function for \`names-a-page\` gave no verdict: ${why}.`);
    assertPlain(reason);
  }
});

test("one that no code scores is a mistake of Sonometer's own", async () => {
  await assert.rejects(scoreOwn(asked({ question: "Does it?" })), /no code scores/);
  await assert.rejects(scoreOwn(asked(() => assert.fail(), { name: "another" })), /another/);
});

test("the built file, cut after any of its statements, scores nothing", async (t) => {
  const { cut, whole } = await cuts(t, "score");
  assert.ok(cut.every((it) => !("scoreOwn" in it)));
  assert.ok("scoreOwn" in whole);
});
