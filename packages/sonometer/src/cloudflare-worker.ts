// The one place that holds the token, in a thread of its own. An adapter runs in
// the main thread and may bring a library that puts itself in the place of the
// network there. It makes the one request that it is asked for, and tells what
// came of it. It never tells an error in its own words, which could hold a
// secret.
import { Agent, type RequestOptions, request } from "node:https";
import { parentPort, workerData } from "node:worker_threads";
import type { Tried } from "../types/answers.d.ts";
import type { FromWorker, Given, ToWorker } from "./cloudflare.ts";
import { withoutSecrets } from "./secrets.ts";

/** Nobody reads a longer answer. */
const MOST_BYTES = 8 * 1024 * 1024;

const { account, token, origin, ca }: Given = workerData;
const port = parentPort;
if (port === null) throw new Error("it is not a worker");

const url = new URL(`/client/v4/accounts/${account}/ai/v1/chat/completions`, origin);
if (url.protocol !== "https:") throw new Error("the address is not https");

const options: RequestOptions = {
  method: "POST",
  // Of its own, so that no proxy of the environment is asked.
  agent: new Agent({ keepAlive: false }),
  // Also when the environment says not to check.
  rejectUnauthorized: true,
  ...(ca === undefined ? {} : { ca }),
};
const headers = {
  authorization: `Bearer ${token}`,
  "content-type": "application/json",
  accept: "application/json",
  // Nobody here unpacks an answer, and an error's code has to be seen.
  "accept-encoding": "identity",
  // An account can have a gateway, which could answer from its cache, ask again
  // by itself and keep a log.
  "cf-aig-skip-cache": "true",
  "cf-aig-max-attempts": "1",
  "cf-aig-collect-log": "false",
};

/** Makes one request. It follows no redirect. */
function make(body: string, cut: AbortSignal): Promise<Tried> {
  const { promise, resolve } = Promise.withResolvers<Tried>();
  const bytes = Buffer.from(body);
  const sent = request(url, {
    ...options,
    headers: { ...headers, "content-length": bytes.length },
    signal: cut,
  });
  sent.on("error", () => resolve("cut_off"));
  sent.on("response", (answer) => {
    const chunks: Buffer[] = [];
    let size = 0;
    answer.on("data", (chunk: Buffer) => {
      size += chunk.length;
      chunks.push(chunk);
      if (size <= MOST_BYTES) return;
      resolve("too_long");
      sent.destroy();
    });
    answer.on("error", () => resolve("cut_off"));
    answer.on("close", () => resolve("cut_off"));
    answer.on("end", () => {
      const text = new TextDecoder().decode(Buffer.concat(chunks));
      const header = (name: string) => answer.headers[name]?.toString() ?? null;
      const arrived = {
        status: answer.statusCode ?? 0,
        retry_after: header("retry-after"),
        cache_status: header("cf-aig-cache-status"),
        body: withoutSecrets(text, [account, token]),
      };
      resolve({ arrived });
    });
  });
  sent.end(bytes);
  return promise;
}

let open: AbortController | undefined;
port.postMessage("ready" satisfies FromWorker);
// The last line, because it keeps the worker going. One that was cut short ends
// by itself, and nobody waits for it.
port.on("message", async (asked: ToWorker) => {
  if (asked === "cut") return open?.abort();
  open = new AbortController();
  const tried = await make(asked.send, open.signal);
  port.postMessage({ number: asked.number, tried } satisfies FromWorker);
});
