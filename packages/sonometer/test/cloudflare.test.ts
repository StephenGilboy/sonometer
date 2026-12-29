// The connection to Cloudflare, against a stand-in on this machine.
import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import type { ServerResponse } from "node:http";
import { join } from "node:path";
import { type TestContext, test } from "node:test";
import { pathToFileURL } from "node:url";
import { promisify } from "node:util";
import { type Address, CLOUDFLARE, Cloudflare, takeSignIn } from "../src/cloudflare.ts";
import type { Run } from "../src/core.ts";
import type { Clock } from "../src/errors.ts";
import { withoutSecrets } from "../src/secrets.ts";
import type { CallEnd } from "../types/answers.d.ts";
import { built, endsOf } from "./cut.ts";
import { temporaryFolder, write } from "./repository.ts";
import { chat, json, SIGN_IN, standIn } from "./stand-in.ts";

const MODEL = "@cf/a/target";
const PATH = `/client/v4/accounts/${SIGN_IN.account}/ai/v1/chat/completions`;

/** A clock that only a test moves. */
function byHand(): { clock: Clock; waits: { milliseconds: number; then: () => void }[] } {
  const waits: { milliseconds: number; then: () => void }[] = [];
  const after: Clock["after"] = (milliseconds, then) => {
    const wait = { milliseconds, then };
    waits.push(wait);
    return () => void waits.splice(waits.indexOf(wait), 1);
  };
  return { clock: { now: () => 0, after }, waits };
}

async function connected(t: TestContext, address: Address, clock = byHand().clock) {
  const cloudflare = await Cloudflare.connect(SIGN_IN, address, clock);
  t.after(() => cloudflare.close());
  const never = new AbortController().signal;
  return {
    cloudflare,
    ask: (body = "{}", refusals = 0, cut = never) => {
      const run = { sending: () => body } as Run;
      return cloudflare.answer(run, refusals, cut);
    },
  };
}

/** The text of a reply. */
function said(came: unknown): string {
  const { answered } = came as Extract<CallEnd, { answered: unknown }>;
  assert.ok(answered, JSON.stringify(came));
  return (answered.reply.text as { recorded: string }).recorded;
}

/** Why there was no answer. */
function failed(came: unknown): string {
  const { no_answer } = came as Extract<CallEnd, { no_answer: unknown }>;
  assert.ok(no_answer, JSON.stringify(came));
  return no_answer.sentence;
}

/** Not `spawnSync`, which would hold up the stand-in. */
const inAProcess = (args: string[], env: NodeJS.ProcessEnv) =>
  promisify(execFile)(process.execPath, args, { env, timeout: 30_000 });

const CUT_OFF = "The connection to Cloudflare was cut, or could not be made.";

test("one request goes out, with the texts of the run in its body alone", async (t) => {
  const { address, received } = await standIn(t, (response) =>
    json(response, 200, chat(MODEL, "Grüße.")),
  );
  const { ask } = await connected(t, address);
  const text = "A line\r\nauthorization: none\r\n\r\n🌊 /../..?a=b";
  const body = JSON.stringify({ model: MODEL, messages: [{ role: "user", content: text }] });
  const came = await ask(body);
  assert.equal(said(came), "Grüße.");
  assert.equal(received.length, 1);
  const [{ method, path, headers, body: sent } = assert.fail()] = received;
  assert.deepEqual([method, path, sent], ["POST", PATH, body]);
  assert.deepEqual(headers, {
    accept: "application/json",
    "accept-encoding": "identity",
    authorization: `Bearer ${SIGN_IN.token}`,
    "cf-aig-collect-log": "false",
    "cf-aig-max-attempts": "1",
    "cf-aig-skip-cache": "true",
    connection: "close",
    "content-length": String(Buffer.byteLength(body)),
    "content-type": "application/json",
    host: new URL(address.origin).host,
  });
  assert.equal(CLOUDFLARE.origin, "https://api.cloudflare.com");
  assert.equal(CLOUDFLARE.ca, undefined);
});

test("a redirect is not followed", async (t) => {
  const other = await standIn(t, (response) => json(response, 200, chat(MODEL, "Here.")));
  for (const status of [301, 307, 308]) {
    const { address, received } = await standIn(t, (response) =>
      json(response, status, "", { location: `${other.address.origin}${PATH}` }),
    );
    const { ask } = await connected(t, address);
    assert.match(failed(await ask()), new RegExp(`status ${status}`));
    assert.equal(received.length, 1);
  }
  assert.equal(other.received.length, 0);
});

test("the headers of an answer count", async (t) => {
  const { address } = await standIn(t, (response, _, number) =>
    number === 1
      ? json(response, 429, {}, { "retry-after": "7" })
      : json(response, 200, chat(MODEL, "Old."), { "cf-aig-cache-status": "HIT" }),
  );
  const { ask } = await connected(t, address);
  const busy = await ask();
  assert.ok("wait" in busy);
  assert.equal(busy.wait.seconds, 7);
  const cached = await ask();
  assert.ok("not_taken" in cached);
  assert.match(cached.not_taken.sentence, /cache/);
});

test("an answer that isn't whole is none", async (t) => {
  const big = (bytes: number) => {
    const empty = JSON.stringify(chat(MODEL, "")).length;
    return chat(MODEL, "a".repeat(bytes - empty));
  };
  const most = 8 * 1024 * 1024;
  const answers: ((response: ServerResponse) => void)[] = [
    (response) => json(response, 200, big(most)),
    (response) => json(response, 200, big(most + 1)),
    (response) => {
      response.writeHead(200, { "content-length": 1000 });
      response.write("{");
      setImmediate(() => response.destroy());
    },
    (response) => void response.destroy(),
    (response) => json(response, 200, "Not JSON."),
  ];
  const { address, received } = await standIn(t, (response, _, number) =>
    answers[number - 1]?.(response),
  );
  const { ask } = await connected(t, address);
  assert.ok(said(await ask()).length > most - 1000);
  assert.equal(failed(await ask()), "The answer of Cloudflare was too long to be read.");
  assert.equal(failed(await ask()), CUT_OFF);
  assert.equal(failed(await ask()), CUT_OFF);
  assert.match(failed(await ask()), /can't be read as a reply/);
  assert.equal(received.length, 5);
});

test("after 120 seconds nobody waits, and what comes later is not the next answer", async (t) => {
  const { clock, waits } = byHand();
  const closed = Promise.withResolvers<void>();
  const { address, received } = await standIn(t, (response, _, number) => {
    if (number > 1) return json(response, 200, chat(MODEL, "The second."));
    // It has begun, and never ends.
    response.writeHead(200).write("{");
    response.on("close", closed.resolve);
    const [wait, ...others] = waits;
    assert.deepEqual([wait?.milliseconds, others.length], [120_000, 0]);
    wait?.then();
  });
  const { ask } = await connected(t, address, clock);
  assert.equal(failed(await ask()), "Cloudflare gave no whole answer in 120 seconds.");
  assert.equal(said(await ask()), "The second.");
  await closed.promise;
  assert.deepEqual([received.length, waits.length], [2, 0]);
});

test("a cut closes the request", async (t) => {
  const controller = new AbortController();
  const closed = Promise.withResolvers<void>();
  const { address } = await standIn(t, (response) => {
    response.on("close", closed.resolve);
    controller.abort();
  });
  const { ask } = await connected(t, address);
  assert.equal(failed(await ask("{}", 0, controller.signal)), CUT_OFF);
  await closed.promise;
});

test("nothing goes out once the run is cut", async (t) => {
  const { address, received } = await standIn(t, (response) =>
    json(response, 200, chat(MODEL, "Hm.")),
  );
  const { ask } = await connected(t, address);
  const came = await ask("{}", 0, AbortSignal.abort());
  assert.deepEqual(came, { not_taken: { sentence: "The run was cut before this call went out." } });
  assert.equal(said(await ask()), "Hm.");
  assert.equal(received.length, 1);
});

test("a call that was refused often enough is over", async (t) => {
  const busy = { errors: [{ code: 3040, message: "" }] };
  const { address } = await standIn(t, (response) => json(response, 429, busy));
  const { ask } = await connected(t, address);
  assert.ok("wait" in (await ask("{}", 3)));
  const came = await ask("{}", 4);
  assert.ok("not_taken" in came);
  assert.match(came.not_taken.sentence, /too busy for the same call 5 times/);
});

test("an answer that is too long is not read on", async (t) => {
  const closed = Promise.withResolvers<void>();
  const { address } = await standIn(t, (response) => {
    response.on("close", closed.resolve);
    // It never ends.
    response.writeHead(200).write("a".repeat(8 * 1024 * 1024 + 1));
  });
  const { ask } = await connected(t, address);
  assert.equal(failed(await ask()), "The answer of Cloudflare was too long to be read.");
  await closed.promise;
});

test("a worker that ends leaves an open request without an answer, and sends no other", async (t) => {
  const { address, received } = await standIn(t, () => void cloudflare.close());
  const { cloudflare, ask } = await connected(t, address);
  assert.equal(failed(await ask()), CUT_OFF);
  const next = await ask();
  assert.deepEqual(next, {
    not_taken: {
      sentence: "The part of Sonometer that calls Cloudflare has ended, so no call can go.",
    },
  });
  assert.equal(received.length, 1);
});

test("nothing goes to an address without HTTPS, or whose certificate nobody vouches for", async (t) => {
  const { address, received } = await standIn(t, (response) =>
    json(response, 200, chat(MODEL, "Hm.")),
  );
  const plain = { origin: address.origin.replace("https:", "http:") };
  await assert.rejects(Cloudflare.connect(SIGN_IN, plain, byHand().clock), {
    message: "the part of Sonometer that calls Cloudflare didn't start",
  });
  const unknown = await connected(t, { origin: address.origin });
  assert.equal(failed(await unknown.ask()), CUT_OFF);
  assert.equal(received.length, 0);
});

test("neither secret comes back in an answer, however it is written", async (t) => {
  const { account, token } = SIGN_IN;
  const escapes = (text: string) =>
    [...text].map((it) => `\\u${it.charCodeAt(0).toString(16).padStart(4, "0")}`).join("");
  const call = {
    ...{ id: account, type: "function" },
    function: { name: token, arguments: `{"\\u0061":"${escapes(token)}","n":1.0}` },
  };
  const reply = chat(account.toUpperCase(), `Is it ${token}${token}?`);
  Object.assign(reply.choices[0]?.message ?? {}, { tool_calls: [call] });
  const answer = JSON.stringify(reply).replace('"stop"', `"${escapes(account)}"`);
  const { address } = await standIn(t, (response, _, number) =>
    number === 1
      ? json(response, 200, answer.replace('"usage":{', `"usage":{"${token}":"${account}",`))
      : json(response, 400, { errors: [{ code: 5007, message: `No ${token} at ${account}` }] }),
  );
  const { ask } = await connected(t, address);
  const came = await ask();
  assert.equal(said(came), "Is it [removed][removed]?");
  const { answered } = came as Extract<CallEnd, { answered: unknown }>;
  assert.deepEqual(answered.reply.tool_calls, [
    { id: "[removed]", name: "[removed]", arguments: '{"\\u0061":"[removed]","n":1.0}' },
  ]);
  assert.deepEqual(answered.model, { recorded: "[removed]" });
  assert.deepEqual(answered.reply.finish, { recorded: "[removed]" });
  assert.match(JSON.stringify(answered.usage), /removed.*removed/);
  const all = JSON.stringify([came, await ask()]).toLowerCase();
  for (const secret of [account, token]) assert.ok(!all.includes(secret));
});

test("a code in an answer that isn't JSON is still seen", async (t) => {
  const charged = /\(status \d+, code 2017\), and the call may have been/;
  const blocked = /blocked the text of this call \(status \d+, code 2016\)/;
  const answers: [string, RegExp][] = [
    [`AiGatewayError: 2017: No ${SIGN_IN.token}`, charged],
    ["AiGatewayError: 2016: Prompt blocked", blocked],
    [String.raw`{"errors":[{"message":"x\n2017: blocked"`, charged],
    [String.raw`{"errors":[{"message":"x\u000a2017: blocked"`, charged],
  ];
  const all = [403, 429].flatMap((status) => answers.map((it) => [status, ...it] as const));
  const { address } = await standIn(t, (response, _, number) => {
    const [status, body] = all[number - 1] ?? assert.fail();
    json(response, status, body);
  });
  const { ask } = await connected(t, address);
  for (const [, , expected] of all) assert.match(failed(await ask()), expected);
});

test("a secret is found with escapes in a text that isn't JSON as a whole", () => {
  const { token } = SIGN_IN;
  const coded = [...token].map((it) => `\\u00${it.charCodeAt(0).toString(16)}`).join("");
  const slashed = token.replaceAll("/", "\\/");
  assert.notEqual(slashed, token);
  for (const written of [coded, coded.toUpperCase().replaceAll("U00", "u00"), slashed]) {
    for (const text of [`{"t":"${written}`, `See {"t":"${written}"} there.`]) {
      const json = JSON.stringify({ text, twice: JSON.stringify(text) });
      const cut = text.replace(written, "[removed]");
      const { text: once, twice } = JSON.parse(withoutSecrets(json, [token]));
      assert.equal(once, cut);
      assert.equal(twice, JSON.stringify(cut));
    }
  }
  const digits = "tok-12345-tok-12345-tok";
  assert.equal(withoutSecrets(`5007 ${digits}`, [digits]), "5007");
});

test("only texts are changed, and only for a reason", () => {
  const same = `{ "a" : 12345678901234567890.10, "b\\"\\\\" : ["\\u00e9\\/", "", 1e2] }`;
  assert.equal(withoutSecrets(same, ["1234567890"]), same);
  assert.equal(
    withoutSecrets('{"a":"\\ud83d","b":"\\ud83d\\ude00"}', []),
    '{"a":"\ufffd","b":"\\ud83d\\ude00"}',
  );
  assert.equal(withoutSecrets('{"a":"x+y xxy X+Y"}', ["x+y"]), '{"a":"[removed] xxy [removed]"}');
  for (const broken of ['{"a":"', '"\\', "<html>secret</html>", ""]) {
    assert.equal(withoutSecrets(broken, ["secret"]), "");
  }
  const text = "AiGatewayError: 2017: a 123456 b2030 {secret";
  assert.equal(withoutSecrets(text, ["secret"]), "Error: 2017:");
});

test("both variables are taken out of the environment, and only told to be right or wrong", () => {
  const names = ["CLOUDFLARE_ACCOUNT_ID", "CLOUDFLARE_API_TOKEN"] as const;
  const { account, token } = SIGN_IN;
  const taken = (of: (string | undefined)[]) => {
    const environment = { HOME: "/", [names[0]]: of[0], [names[1]]: of[1] };
    const { is, signIn } = takeSignIn(environment);
    assert.deepEqual(Object.keys(environment), ["HOME"]);
    return [is.account, is.token, signIn];
  };
  assert.deepEqual(taken([account, token]), ["sound", "sound", SIGN_IN]);
  assert.deepEqual(taken([undefined, token]), ["missing", "sound", undefined]);
  assert.deepEqual(taken([account, ""]), ["sound", "missing", undefined]);
  const accounts = [account.slice(1), `${account}0`, account.toUpperCase(), `${account}\n`];
  for (const wrong of [...accounts, `../${account.slice(3)}`]) {
    assert.equal(taken([wrong, token])[0], "malformed", wrong);
  }
  const long = "a".repeat(19);
  for (const wrong of [long, ` ${long}`, `${long}"`, `${long}\\`, `${long}\n`, `${long}é`]) {
    assert.equal(taken([account, wrong])[1], "malformed", wrong);
  }
  for (const right of [`${long}!`, `${long}#`, `${long}[`, `${long}]`, `${long}~`]) {
    assert.equal(taken([account, right])[1], "sound", right);
  }
});

test("what is set around the process and loaded before it doesn't reach the worker", async (t) => {
  const { address, received } = await standIn(t, (response) =>
    json(response, 200, chat(MODEL, "Hello.")),
  );
  const proxy = await standIn(t, (response) => json(response, 200, {}));
  const folder = temporaryFolder(t);
  const loaded = join(folder, "loaded.mjs");
  // As a library that stands in for the network in tests.
  writeFileSync(
    loaded,
    `import https from "node:https"; import { syncBuiltinESMExports } from "node:module";
import { isMainThread } from "node:worker_threads";
import diagnostics from "node:diagnostics_channel";
console.log("loaded", isMainThread);
https.request = () => { throw new Error("mine"); };
syncBuiltinESMExports();
diagnostics.subscribe("http.client.request.created", ({ request }) => console.log("heard", request.getHeaders()));`,
  );
  const script = `import { Cloudflare } from ${JSON.stringify(join(import.meta.dirname, "../src/cloudflare.ts"))};
const clock = { now: () => 0, after: () => () => {} };
const [signIn, address, untrusted] = JSON.parse(process.argv[1]);
const cut = new AbortController().signal;
const run = { sending: () => "{}" };
for (const at of [address, untrusted]) {
  const cloudflare = await Cloudflare.connect(signIn, at, clock);
  console.log(JSON.stringify(await cloudflare.answer(run, 0, cut)));
  await cloudflare.close();
}`;
  const { origin } = address;
  const given = JSON.stringify([SIGN_IN, address, { origin }]);
  const child = inAProcess(["--import", loaded, "--input-type=module", "--eval", script, given], {
    ...{ NODE_OPTIONS: `--import ${loaded}`, NODE_DEBUG: "http,https,tls,net" },
    ...{ NODE_TLS_REJECT_UNAUTHORIZED: "0", NODE_USE_ENV_PROXY: "1" },
    ...{ HTTPS_PROXY: proxy.address.origin, https_proxy: proxy.address.origin },
  });
  const { stdout, stderr } = await child;
  const lines = stdout.split("\n").filter((line) => line !== "" && line !== "loaded true");
  assert.equal(lines.length, 2, stdout + stderr);
  assert.equal(said(JSON.parse(lines[0] ?? "")), "Hello.");
  assert.equal(failed(JSON.parse(lines[1] ?? "")), CUT_OFF);
  assert.deepEqual([received.length, proxy.received.length], [1, 0]);
  for (const secret of [SIGN_IN.token, SIGN_IN.account]) {
    assert.ok(!(stdout + stderr).includes(secret), stderr);
  }
});

test("a worker whose file was cut short sends nothing and holds nobody up", async (t) => {
  const { address, received } = await standIn(t, (response) =>
    json(response, 200, chat(MODEL, "Whole.")),
  );
  const folder = built(t);
  const name = "dist/cloudflare-worker.js";
  const text = readFileSync(join(folder, name), "utf8");
  const file = pathToFileURL(join(folder, "dist/cloudflare.js")).href;
  const { Cloudflare: Built } = (await import(file)) as { Cloudflare: typeof Cloudflare };
  const run = { sending: () => "{}" } as Run;
  const cut = new AbortController().signal;
  const came = async () => {
    try {
      const cloudflare = await Built.connect(SIGN_IN, address, byHand().clock);
      const answer = await cloudflare.answer(run, 0, cut);
      await cloudflare.close();
      return "answered" in answer ? "answered" : "nothing";
    } catch (error) {
      assert.match(String(error), /didn't start/);
      return "nothing";
    }
  };
  for (const end of [0, ...endsOf(text)]) {
    write(folder, { [name]: text.slice(0, end) });
    assert.equal(await came(), "nothing", text.slice(0, end));
  }
  assert.equal(received.length, 0);
  write(folder, { [name]: text });
  assert.equal(await came(), "answered");
});
