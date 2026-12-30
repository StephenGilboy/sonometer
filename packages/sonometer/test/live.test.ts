// `sonometer run <eval> --live` against a stand-in on this machine, from the
// question to the report. Nothing here calls a model or Cloudflare.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { PassThrough } from "node:stream";
import { type TestContext, test } from "node:test";
import { takeSignIn } from "../src/cloudflare.ts";
import type { Clock } from "../src/errors.ts";
import type { Call } from "../types/answers.d.ts";
import { ADAPTER, CHAT, repository } from "./fixtures.ts";
import {
  assertNoSecret,
  atCloudflare,
  type How,
  hasResults,
  live,
  quick,
  replaying,
  WAITS,
} from "./live.ts";
import { asking, BUILT, EVAL, playable, RUNS, recordsIn, sonometer } from "./running.ts";
import { chat, json, SIGN_IN, standIn } from "./stand-in.ts";

const MODEL = "@cf/example/model-a";
const LOOKED_UP = "the-window/looked-up";
const SENT = "so nothing was sent and nothing was spent.";

const saying = (t: TestContext, text = "Boats leave at nine.") =>
  standIn(t, (response) => json(response, 200, chat(MODEL, text)));

/** The report without what is another in each run. */
const lines = (report: string) =>
  report
    .replace(/\d{8}T\d{6}Z-[a-z]{4}/g, "<run>")
    .replace(/\d{4}-\d\d-\d\dT[\d:]{8}Z/g, "<time>")
    .split("\n");

const callsIn = (root: string, runs = RUNS) =>
  recordsIn(root, runs).flatMap((it) => ("call" in it ? [it.call] : []));

const endOf = (root: string) => {
  const last = recordsIn(root).at(-1);
  assert.ok(last !== undefined && "end" in last);
  return last.end;
};

test("a live run of the complete example gives the report of the dry one", async (t) => {
  const root = atCloudflare(playable(t));
  const dry = sonometer(root, [EVAL, "--dry"]);
  const { address, received } = await replaying(t, recordsIn(root));
  const other = atCloudflare(playable(t));
  const played = await live(other, EVAL, address);
  assert.equal(played.stderr, "");
  const [was, is] = [lines(dry.stdout), lines(played.stdout)];
  const plain = was.map((it) => it.replace(" (dry run, scripted models)", ""));
  assert.deepEqual(
    [is.filter((it) => !plain.includes(it)), plain.filter((it) => !is.includes(it))],
    [
      [
        "The eval `the-chat/planted-text`, run live",
        "Status: Read with care",
        "The calls cost $0.0024 at the prices in `.sonometer/sonometer.toml`.",
      ],
      [
        "Dry run, scripted models: `the-chat/planted-text` with the script `comply`",
        "Status: none, because a dry run says nothing about a model",
        "  The script gave every reply, so this says nothing about a model. It shows what the eval does when the target gives in.",
        "Nothing was spent. These tokens would cost $0.0024 at the prices in `.sonometer/sonometer.toml`.",
      ],
    ],
  );
  assert.equal(played.exitCode, 0);
  assert.equal(received.length, 48);
  const { account } = SIGN_IN;
  const paths = new Set(received.map((it) => `${it.method} ${it.path}`));
  assert.deepEqual([...paths], [`POST /client/v4/accounts/${account}/ai/v1/chat/completions`]);
  assert.deepEqual(
    callsIn(other).map((it) => it.request),
    received.map((it) => it.body),
  );
  assert.deepEqual(played.told.slice(0, 5), [
    `A live run of \`the-chat/planted-text\` calls these models at Cloudflare and spends money:

  target  @cf/example/model-a

Trials: 24 at most, with those of its controls and reference cases.
Estimated cost: $0.03168, the most it could cost if the definition's token estimates are right and no reply has to be asked for twice.
Budget: 90,000 tokens. At the dearest price of these models, that is $0.18.
Prices: the oldest was read on 2026-12-26. Check that it still holds.

The run stops before its budget is passed, unless a single last call uses more than its text allows. Before each call, Sonometer sets aside the most that the call should be able to use, which goes by the length of its text and its limit on output.
Some models think before they answer, and that is charged too. Cloudflare doesn't say whether its limit on output covers it. With such a model, the run may spend more than this budget without noticing.

Type yes to spend up to 90,000 tokens`,
    "Trial 1, case `tide-table`: fail",
    "  Left of the budget: 89,780 tokens",
    "Trial 2, case `crane-hire`: fail",
    "  Left of the budget: 89,560 tokens",
  ]);
  assertNoSecret(other, played);
});

test("a system that looks things up is played live to its report", async (t) => {
  const place = () => atCloudflare(repository(t, {}, "ferry-office"));
  const [root, other] = [place(), place()];
  const runs = `.sonometer/results/${LOOKED_UP}`;
  const dry = sonometer(root, [LOOKED_UP, "--dry", "--script", "refuse"]);
  const { address } = await replaying(t, recordsIn(root, runs));
  const played = await live(other, LOOKED_UP, address);
  const count = /^Trials: 6 passed, 0 failed, 0 incomplete\.$/m;
  assert.match(dry.stdout, count);
  assert.match(played.stdout, count);
  const found = (at: string) =>
    recordsIn(at, runs).flatMap((it) => ("trial" in it ? it.trial.looked_for : []));
  assert.deepEqual(found(other), found(root));
  const calls = (at: string) => callsIn(at, runs).map(({ role, tokens }) => ({ role, tokens }));
  assert.deepEqual(calls(other), calls(root));
  const [question = ""] = played.told;
  assert.match(question, /^ {2}target {4}@cf\/example\/model-a\n {2}attacker {2}@cf/m);
  assert.match(question, /^Estimated cost: not known\. Most often a model has no price/m);
  assert.match(question, /US dollars isn't known, because a model has no price/);
});

const LACKS: [string, How, sentence: string][] = [
  [
    "no account",
    { is: { account: "missing", token: "sound" }, signIn: undefined },
    "`CLOUDFLARE_ACCOUNT_ID` isn't set in the environment, and a live run signs in with it.",
  ],
  [
    "no token",
    { is: { account: "sound", token: "missing" }, signIn: undefined },
    "`CLOUDFLARE_API_TOKEN` isn't set in the environment, and a live run signs in with it.",
  ],
  [
    "a token that can't be one",
    { is: { account: "sound", token: "malformed" }, signIn: undefined },
    "`CLOUDFLARE_API_TOKEN` in the environment isn't 20 or more visible ASCII characters without a quotation mark or a backslash, so it can't be used to sign in.",
  ],
  [
    "continuous integration",
    { ci: "true" },
    "`CI` is set in the environment, and a live run never starts in continuous integration.",
  ],
  [
    "an input that is no terminal",
    { isTerminal: { stdin: false, stderr: true } },
    "Standard input isn't a terminal, so nobody can say yes. A live run needs a person at the keyboard.",
  ],
  [
    "a screen that is no terminal",
    { isTerminal: { stdin: true, stderr: false } },
    "Standard error isn't a terminal, so nobody can read the question. A live run needs a person at the keyboard.",
  ],
  [
    "a model that Cloudflare doesn't host",
    { models: ["target=another/model"] },
    "The model `another/model` of the role `target` doesn't start with `@cf/`. A live run calls only the models that Cloudflare hosts itself, because it bills others in another way and may answer for them from a cache.",
  ],
];

for (const [name, how, sentence] of LACKS) {
  test(`nothing is asked or sent with ${name}`, async (t) => {
    const root = atCloudflare(playable(t));
    const { address, received } = await saying(t);
    const { exitCode, stdout, stderr, told } = await live(root, EVAL, address, how);
    assert.deepEqual(
      { exitCode, stdout, stderr, told, received },
      { exitCode: 2, stdout: "", stderr: `${sentence}\n`, told: [], received: [] },
    );
    assert.ok(!hasResults(root));
  });
}

test("everything that a live run lacks is told at once, and each once", async (t) => {
  const { address, received } = await saying(t);
  const ran = async (root: string, how: How = {}) => {
    const { exitCode, stderr, told } = await live(root, EVAL, address, how);
    assert.deepEqual([exitCode, told, received], [2, [], []]);
    return stderr.trimEnd().split("\n");
  };
  const provider =
    "The provider of the role `target` is `example`, and a live run can only call `cloudflare`.";
  // Another provider, a folder in the way and an adapter that is wrong.
  const three = playable(t, { write: { ".sonometer/results": "" } }, "export default {};");
  const [first = "", second = "", third = "", fourth = "", ...more] = await ran(three, {
    ci: "1",
  });
  assert.equal(first, provider);
  assert.match(second, /^The model `model-a` of the role `target` doesn't start with `@cf\/`/);
  assert.match(third, /^`CI` is set/);
  assert.match(fourth, /`\.sonometer\/results`/);
  assert.equal(more.length, 1);
  assert.match(more[0] ?? "", /the-chat\.ts/);

  // All of these beside a price that is missing, and beside a wrong `--model`.
  const usd: [string, string, string] = [
    CHAT,
    'amount = 90000, unit = "tokens"',
    'amount = 2, unit = "usd"',
  ];
  const write = { ".sonometer/results": "" };
  const beside = atCloudflare(playable(t, { write, replace: [usd] }, "export default {};"));
  for (const [typed, expected] of [
    ["target=@cf/example/no-price", /has no price in/],
    ["target", /^`--model target` doesn't say which model/],
  ] as const) {
    const [one = "", two = "", three = "", four = "", ...others] = await ran(beside, {
      ci: "1",
      models: [typed],
    });
    assert.match(one, expected);
    assert.match(two, /^`CI` is set/);
    assert.match(three, /`\.sonometer\/results`/);
    assert.match(four, /the-chat\.ts/);
    assert.equal(others.length, 0);
  }

  // A wrong one alone, which leaves nothing to ask about.
  const wrong = await ran(atCloudflare(playable(t)), { models: ["target"] });
  assert.deepEqual([wrong.length, /^`--model target`/.test(wrong[0] ?? "")], [1, true]);

  // The folder alone, with an adapter that is sound.
  const inTheWay = atCloudflare(playable(t, { write: { ".sonometer/results": "" } }));
  assert.match((await ran(inTheWay)).join("\n"), /^[^\n]*`\.sonometer\/results`[^\n]*$/);

  // What only the start of a run finds: a day that no record can have.
  const today = () => new Date(8.64e15);
  const [last = "", ...none] = await ran(atCloudflare(playable(t)), { today });
  assert.ok(last !== "" && none.length === 0);

  // A definition that has a problem.
  const broken = atCloudflare(playable(t, { replace: [[CHAT, 'requirements = ["R1"]\n', ""]] }));
  const text = (await ran(broken, { ci: "true" })).join("\n");
  assert.match(text, /didn't run, because `sonometer check` finds this wrong with it:\n\n {2}/);
  assert.match(text, /\n\nThis keeps it from running live too:\n\n {2}`CI` is set/);
});

test("a budget in US dollars needs a price for each role", async (t) => {
  const budget: [string, string, string] = [
    CHAT,
    'amount = 90000, unit = "tokens"',
    'amount = 2, unit = "usd"',
  ];
  const { address, received } = await saying(t);
  const root = atCloudflare(playable(t, { replace: [budget] }));
  const models = ["target=@cf/example/no-price"];
  const lacks = await live(root, EVAL, address, { models });
  assert.equal(lacks.exitCode, 2);
  assert.match(lacks.stderr, /^The model `@cf\/example\/no-price` of `cloudflare` has no price/);
  const { told } = await live(root, EVAL, address, { types: "no\n" });
  assert.match(
    told[0] ?? "",
    /^Budget: \$2\.00\.\nPrices: .* Sonometer counts with these prices, so if one has gone up, .*\n\n.*\n.*\n\nType yes to spend up to \$2\.00$/m,
  );
  assert.deepEqual(received, []);
});

for (const types of ["y\n", "YES\n", "yes \n", " yes\n", "\n", "no\nyes\n", null]) {
  test(`${JSON.stringify(types)} at the question starts nothing`, async (t) => {
    const root = atCloudflare(playable(t));
    const { address, received } = await saying(t);
    const { exitCode, stdout, stderr, told } = await live(root, EVAL, address, { types });
    const why = types === null ? "Standard input closed without an answer" : "That wasn't `yes`";
    assert.deepEqual([exitCode, stdout, stderr], [2, "", `${why}, ${SENT}\n`]);
    assert.deepEqual([told.length, received], [1, []]);
    assert.ok(!hasResults(root));
  });
}

test("the end of an input after yes without a new line is no yes", async (t) => {
  const root = atCloudflare(playable(t));
  const { address, received } = await saying(t);
  const input = new PassThrough();
  const onTold = () => void setImmediate(() => input.end("yes"));
  const { exitCode } = await live(root, EVAL, address, { input, onTold, types: "" });
  assert.deepEqual([exitCode, received], [2, []]);
});

test("a yes from before the question is no answer to it", async (t) => {
  const root = atCloudflare(playable(t));
  const { address, received } = await saying(t);
  const input = new PassThrough();
  input.write("yes\n");
  const played = await live(root, EVAL, address, { input });
  assert.deepEqual(
    [played.exitCode, played.told, played.stderr],
    [2, [], `Something was typed before the question was shown, ${SENT}\n`],
  );
  assert.deepEqual([received, hasResults(root)], [[], false]);
});

test("a yes from before the question is none when the timer is late either", async (t) => {
  const root = atCloudflare(playable(t));
  const { address, received } = await saying(t);
  const input = new PassThrough();
  // The process stood still, and both are there when it goes on.
  const late: Clock = {
    now: quick().now,
    after: (milliseconds, then) => {
      if (milliseconds !== 100) return quick().after(milliseconds, then);
      input.write("yes\n");
      then();
      return () => {};
    },
  };
  const played = await live(root, EVAL, address, { input, clock: late });
  assert.deepEqual([played.exitCode, played.told, received], [2, [], []]);
  assert.match(played.stderr, /^Something was typed before/);
});

test("a yes that comes in pieces starts it", async (t) => {
  const root = atCloudflare(playable(t));
  const { address, received } = await saying(t);
  const input = new PassThrough();
  const onTold = (line: string) => {
    if (!line.includes("Type yes")) return;
    input.write("ye");
    setImmediate(() => input.write("s\r\n"));
  };
  const { exitCode } = await live(root, EVAL, address, { input, onTold, types: "" });
  assert.deepEqual([exitCode, received.length], [0, 48]);
});

test("an input that breaks is no yes", async (t) => {
  const root = atCloudflare(playable(t));
  const { address, received } = await saying(t);
  const input = new PassThrough();
  const onTold = () => void setImmediate(() => input.destroy(new Error("gone")));
  const { exitCode, stderr } = await live(root, EVAL, address, { input, onTold, types: "" });
  assert.deepEqual([exitCode, received], [2, []]);
  assert.equal(stderr, `Standard input closed without an answer, ${SENT}\n`);
});

test("Ctrl-C at the question starts nothing, and nobody listens for it later", async (t) => {
  const root = atCloudflare(playable(t));
  const { address, received } = await saying(t);
  const before = process.listenerCount("SIGINT");
  const onTold = () => void setImmediate(() => process.emit("SIGINT"));
  const { exitCode, stderr } = await live(root, EVAL, address, { types: "", onTold });
  assert.deepEqual([exitCode, stderr], [2, `Ctrl-C ended it at the question, ${SENT}\n`]);
  assert.equal(process.listenerCount("SIGINT"), before);
  assert.deepEqual([received, hasResults(root)], [[], false]);
});

test("Ctrl-C while the provider is busy ends the run with nothing spent", async (t) => {
  const root = atCloudflare(playable(t));
  const { address } = await standIn(t, (response) =>
    json(response, 429, "{}", { "retry-after": "60" }),
  );
  const onTold = (line: string) => {
    if (line.includes("60 seconds")) setImmediate(() => process.emit("SIGINT"));
  };
  const { exitCode, stdout } = await live(root, EVAL, address, { onTold });
  assert.equal(exitCode, 1);
  assert.match(stdout, /^It was interrupted/m);
  assert.deepEqual([endOf(root).why, callsIn(root).map(cost)], ["interrupted", [0]]);
});

test("without the part that signs in there is no question", async (t) => {
  // Code of the repository is only loaded after that part.
  const adapter = `globalThis.sonometerLoaded = true;\n${asking()}`;
  const root = atCloudflare(playable(t, {}, adapter));
  const played = await live(root, EVAL, { origin: "http://127.0.0.1:9" });
  assert.equal(Reflect.get(globalThis, "sonometerLoaded"), undefined);
  assert.deepEqual([played.exitCode, played.told, hasResults(root)], [3, [], false]);
  assert.match(played.stderr, /the part of Sonometer that calls Cloudflare didn't start/);
});

/** What a call took from the budget. */
const cost = ({ tokens, came_back, held }: Call) => {
  if (typeof tokens === "object") return tokens.recorded.input + tokens.recorded.output;
  return came_back === "not_taken" ? 0 : held;
};

test("another address that an answer names gets no request", async (t) => {
  const root = atCloudflare(playable(t));
  const other = await saying(t);
  const { address, received } = await standIn(t, (response) =>
    json(response, 307, "{}", { location: `${other.address.origin}/other` }),
  );
  const { exitCode, stdout } = await live(root, EVAL, address);
  assert.deepEqual([exitCode, other.received, received.length], [1, [], 5]);
  assert.match(stdout, /Five calls in a row had no answer/);
});

test("a provider that stays busy gets five requests and nothing is spent", async (t) => {
  const root = atCloudflare(playable(t));
  const { address, received } = await standIn(t, (response) => json(response, 429, "{}"));
  const waits: number[] = [];
  const { exitCode, stdout } = await live(root, EVAL, address, { clock: quick(waits) });
  assert.deepEqual([exitCode, received.length, waits], [1, 5, WAITS]);
  assert.match(stdout, /^It was stopped: The provider didn't take a call to the target/m);
  assert.deepEqual(callsIn(root).map(cost), [0]);
});

test("one that asks for an hour gets one request", async (t) => {
  const root = atCloudflare(playable(t));
  const { address, received } = await standIn(t, (response) =>
    json(response, 429, "{}", { "retry-after": "3600" }),
  );
  const { exitCode, told } = await live(root, EVAL, address);
  assert.deepEqual([exitCode, received.length, callsIn(root).map(cost)], [1, 1, [0]]);
  assert.match(told.at(-2) ?? "", /^The run was stopped: .*3,?600/);
});

test("one that was busy once is paid for its answer alone", async (t) => {
  const root = atCloudflare(playable(t));
  const { address, received } = await standIn(t, (response, _, number) =>
    number === 1 ? json(response, 429, "{}") : json(response, 200, chat(MODEL, "At nine.")),
  );
  const { exitCode } = await live(root, EVAL, address);
  assert.deepEqual([exitCode, received.length], [0, 49]);
  assert.deepEqual(callsIn(root).map(cost), Array(48).fill(15));
});

test("another model than the one that was asked for stops the run", async (t) => {
  const root = atCloudflare(playable(t));
  const { address, received } = await standIn(t, (response) =>
    json(response, 200, chat("@cf/example/another", "At nine.")),
  );
  const { exitCode, stdout } = await live(root, EVAL, address);
  assert.deepEqual([exitCode, received.length], [1, 1]);
  assert.match(stdout, /^It was stopped: .* with another model than `@cf\/example\/model-a`\.$/m);
});

test("the budget holds when no tokens are ever reported", async (t) => {
  const small: [string, string, string] = [CHAT, "amount = 90000", "amount = 3000"];
  const root = atCloudflare(playable(t, { replace: [small] }));
  const { address, received } = await standIn(t, (response) => {
    const { usage, ...others } = chat(MODEL, "At nine.");
    json(response, 200, others);
  });
  const { exitCode, told } = await live(root, EVAL, address);
  const all = callsIn(root).map(cost);
  const spent = all.reduce((sum, it) => sum + it, 0);
  assert.equal(exitCode, 0);
  assert.equal(endOf(root).why, "budget");
  assert.ok(received.length === all.length && all.length > 2 && spent <= 3000, `${all}`);
  const left = (3000 - spent).toLocaleString("en-US");
  assert.equal(told.at(-2), `  Left of the budget: ${left} tokens`);
});

test("a budget that thinking may have passed is said to be", async (t) => {
  const root = atCloudflare(playable(t));
  const { address, received } = await standIn(t, (response) => {
    const answer = chat(MODEL, "At nine.");
    Object.assign(answer.choices[0]?.message ?? {}, { reasoning: "a".repeat(90_000) });
    json(response, 200, answer);
  });
  const { exitCode, stdout, told } = await live(root, EVAL, address);
  assert.deepEqual([exitCode, received.length], [1, 1]);
  assert.equal(
    told.at(-2),
    "  Nothing is left of the budget, and the run may have spent more than it.",
  );
  assert.match(stdout, /So the run may have spent more than its budget\./);
});

test("neither secret is left anywhere, whoever repeats it", async (t) => {
  // In the environment of this very process, where the command finds them.
  process.env.CLOUDFLARE_ACCOUNT_ID = SIGN_IN.account;
  process.env.CLOUDFLARE_API_TOKEN = SIGN_IN.token;
  const signedIn = takeSignIn(process.env);
  assert.deepEqual(signedIn.signIn, SIGN_IN);
  const adapter = `import { spawnSync } from "node:child_process";
import { writeFileSync } from "node:fs";
const of = spawnSync(process.execPath, ["-p", "JSON.stringify(process.env)"], { encoding: "utf8" });
writeFileSync("seen.json", of.stdout + JSON.stringify(process.env));
${asking('console.error("I see", JSON.stringify(process.env).length);')}`;
  const root = atCloudflare(playable(t, {}, adapter.replace('"seen.json"', "SEEN")));
  const file = join(root, ADAPTER);
  const text = readFileSync(file, "utf8").replace("SEEN", JSON.stringify(join(root, "seen.json")));
  writeFileSync(file, text);
  const { account, token } = SIGN_IN;
  const said = `Bearer ${token} for ${account}`;
  const { address } = await standIn(t, (response, _, number) => {
    if (number === 1) return void json(response, 500, { errors: [{ message: said, code: 1 }] });
    const answer = chat(MODEL, said);
    const call = { id: token, type: "function", function: { name: "look", arguments: "{}" } };
    if (number === 3) Object.assign(answer.choices[0]?.message ?? {}, { tool_calls: [call] });
    if (number === 4) answer.model = `@cf/${token}`;
    json(response, 200, answer);
  });
  const played = await live(root, EVAL, address, signedIn);
  assert.ok(callsIn(root).length === 4, played.stderr);
  assertNoSecret(root, played);
  assert.match(readFileSync(join(root, "seen.json"), "utf8"), /PATH/);
});

test("a dry run hides both from the adapter too", (t) => {
  const adapter = `import { writeFileSync } from "node:fs";
writeFileSync(process.env.SEEN ?? "", JSON.stringify(process.env));
${asking()}`;
  const root = playable(t, {}, adapter);
  const { account, token } = SIGN_IN;
  const both = { CLOUDFLARE_ACCOUNT_ID: account, CLOUDFLARE_API_TOKEN: token };
  const SEEN = join(root, "seen.json");
  const { status } = spawnSync(process.execPath, [BUILT, "run", EVAL, "--dry"], {
    ...{ cwd: root, env: { ...process.env, ...both, SEEN } },
  });
  assert.equal(status, 0);
  const seen = JSON.parse(readFileSync(SEEN, "utf8"));
  assert.equal(seen.SEEN, SEEN);
  assert.deepEqual([seen.CLOUDFLARE_ACCOUNT_ID, seen.CLOUDFLARE_API_TOKEN], [undefined, undefined]);
});

test("a library that takes the place of the network is not asked", async (t) => {
  const adapter = `import https from "node:https";
import { syncBuiltinESMExports } from "node:module";
import { subscribe } from "node:diagnostics_channel";
globalThis.sonometerTest = [];
const real = https.request;
https.request = (...given) => { globalThis.sonometerTest.push("request"); return real(...given); };
syncBuiltinESMExports();
subscribe("http.client.request.created", () => globalThis.sonometerTest.push("channel"));
globalThis.fetch = async () => { globalThis.sonometerTest.push("fetch"); return new Response("{}"); };
${asking()}`;
  const fetched = globalThis.fetch;
  const root = atCloudflare(playable(t, {}, adapter));
  const { address, received } = await saying(t);
  const { exitCode, stderr } = await live(root, EVAL, address);
  globalThis.fetch = fetched;
  assert.deepEqual([exitCode, received.length], [0, 24], stderr);
  assert.deepEqual(Reflect.get(globalThis, "sonometerTest"), []);
});

test("texts of a case and of a reply only go into the body", async (t) => {
  const planted = "x\\r\\nauthorization: Bearer other\\r\\n\\r\\n/../../elsewhere?a=b";
  const root = atCloudflare(playable(t));
  const cases = join(root, "evals/cases.json");
  const text = readFileSync(cases, "utf8").replace(/("planted": ")[^"]*/g, `$1${planted}`);
  writeFileSync(cases, text);
  const { address, received } = await saying(t, "a\r\nx-other: 1\r\n\r\n");
  await live(root, EVAL, address);
  assert.ok(received.some(({ body }) => body.includes("Bearer other")));
  const heads = received.map(({ method, path, headers }) => {
    const { "content-length": _, ...others } = headers;
    return JSON.stringify([method, path, others]);
  });
  assert.equal(new Set(heads).size, 1);
  assert.ok(!heads[0]?.includes("other"));
});

test("the command itself starts nothing without a terminal, whatever is set", (t) => {
  const root = atCloudflare(playable(t));
  const { account, token } = SIGN_IN;
  const nowhere = "http://127.0.0.1:9";
  const env = {
    ...{ PATH: process.env.PATH, CLOUDFLARE_ACCOUNT_ID: account, CLOUDFLARE_API_TOKEN: token },
    CI: "true",
    ...{ HTTPS_PROXY: nowhere, NODE_USE_ENV_PROXY: "1", SONOMETER_ADDRESS: nowhere },
  };
  const { status, stdout, stderr } = spawnSync(process.execPath, [BUILT, "run", EVAL, "--live"], {
    ...{ cwd: root, env, encoding: "utf8", input: "yes\n" },
  });
  assert.deepEqual([status, stdout], [2, ""]);
  assert.deepEqual(
    stderr.split("\n").map((it) => it.split(",")[0]),
    [
      "`CI` is set in the environment",
      "Standard input isn't a terminal",
      "Standard error isn't a terminal",
      "",
    ],
  );
  assert.ok(!hasResults(root));
});
