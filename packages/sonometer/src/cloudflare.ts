// Asks the models of Workers AI at Cloudflare. What is sent and what an answer
// means is decided in the core. The request itself is made in a worker, which
// alone has the token.
import { Worker } from "node:worker_threads";
import type { Outside, Tried } from "../types/answers.d.ts";
import { afterTry } from "./core.ts";
import type { Clock } from "./errors.ts";
import type { World } from "./run.ts";

/** Where Cloudflare is. A test gives a stand-in with a certificate of its own. */
export type Address = { origin: string; ca?: string };

export const CLOUDFLARE: Address = { origin: "https://api.cloudflare.com" };

export type SignIn = { account: string; token: string };

export type Given = SignIn & Address;

/** One request at a time, each with a number. `cut` closes the one that is open. */
export type ToWorker = { number: number; send: string } | "cut";

export type FromWorker = "ready" | { number: number; tried: Tried };

/** For a whole answer. */
const SECONDS = 120;

const ACCOUNT = /^[0-9a-f]{32}$/;
/** Visible ASCII but for `"` and `\`, so that it can go in a header. */
const TOKEN = /^[!#-[\]-~]{20,}$/;

/**
 * Takes the account and the token out of an environment, so that no code of the
 * repository and no process that it starts reads them there. `signIn` is there
 * when both can be used.
 */
export function takeSignIn(environment: NodeJS.ProcessEnv): {
  is: Pick<Outside, "account" | "token">;
  signIn: SignIn | undefined;
} {
  const take = (name: string) => {
    const value = environment[name] ?? "";
    delete environment[name];
    return value;
  };
  const account = take("CLOUDFLARE_ACCOUNT_ID");
  const token = take("CLOUDFLARE_API_TOKEN");
  const how = (value: string, form: RegExp) => {
    if (value === "") return "missing";
    return form.test(value) ? "sound" : "malformed";
  };
  const is = { account: how(account, ACCOUNT), token: how(token, TOKEN) } as const;
  const isSound = is.account === "sound" && is.token === "sound";
  return { is, signIn: isSound ? { account, token } : undefined };
}

export class Cloudflare {
  private readonly worker: Worker;
  private readonly clock: Clock;
  private readonly ready = Promise.withResolvers<undefined>();
  /** The number of the last request, and who waits for what comes of it. */
  private number = 0;
  private came: ((tried: Tried) => void) | undefined;
  private isGone = false;

  private constructor(given: Given, clock: Clock) {
    this.clock = clock;
    const here = import.meta.url;
    const file = here.endsWith(".ts") ? "./cloudflare-worker.ts" : "./cloudflare-worker.js";
    this.worker = new Worker(new URL(file, here), {
      workerData: given,
      // Nothing that was loaded before Sonometer is loaded there too, and no
      // variable makes Node print a header.
      execArgv: [],
      env: {},
    });
    this.worker.on("message", (message: FromWorker) => {
      if (message === "ready") this.ready.resolve(undefined);
      // One that came too late is told of after the next one has gone.
      else if (message.number === this.number) this.came?.(message.tried);
    });
    // Its words are not told, because nobody checked them for a secret.
    this.worker.on("error", () => this.gone());
    this.worker.on("exit", () => this.gone());
  }

  /** Rejects when the worker doesn't start. Then nothing was sent. */
  static async connect(signIn: SignIn, address: Address, clock: Clock): Promise<Cloudflare> {
    const cloudflare = new Cloudflare({ ...signIn, ...address }, clock);
    await cloudflare.ready.promise;
    return cloudflare;
  }

  private gone(): void {
    this.isGone = true;
    this.ready.reject(new Error("the part of Sonometer that calls Cloudflare didn't start"));
    // Whatever was open may have been charged.
    this.came?.("cut_off");
  }

  /** Makes one try of the open call of a run. */
  answer: World["answer"] = async (run, refusals, cut) => {
    if (this.isGone) {
      const sentence = "The part of Sonometer that calls Cloudflare has ended, so no call can go.";
      return { not_taken: { sentence } };
    }
    if (cut.aborted) {
      return { not_taken: { sentence: "The run was cut before this call went out." } };
    }
    const after = afterTry({ tried: await this.send(run.sending(), cut), refusals });
    return "end" in after ? after.end : after;
  };

  private async send(body: string, cut: AbortSignal): Promise<Tried> {
    const { promise, resolve } = Promise.withResolvers<Tried>();
    const close = () => this.worker.postMessage("cut" satisfies ToWorker);
    this.came = resolve;
    cut.addEventListener("abort", close);
    const cancel = this.clock.after(SECONDS * 1000, () => {
      resolve("too_late");
      close();
    });
    this.number += 1;
    this.worker.postMessage({ number: this.number, send: body } satisfies ToWorker);
    try {
      return await promise;
    } finally {
      cancel();
      cut.removeEventListener("abort", close);
    }
  }

  async close(): Promise<void> {
    await this.worker.terminate();
  }
}
