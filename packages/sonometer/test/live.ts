// Test help: live runs of the examples against a stand-in on this machine. No
// test calls a model or Cloudflare.
import assert from "node:assert/strict";
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { PassThrough } from "node:stream";
import type { SignIn } from "../src/cloudflare.ts";
import { type Around, playLive, WORLD } from "../src/commands/run.ts";
import type { Clock } from "../src/errors.ts";
import { readRepository } from "../src/reader.ts";
import type { Call, Record as Line } from "../types/answers.d.ts";
import { chat, json, SIGN_IN, type StandIn, standIn, type Test } from "./stand-in.ts";
import { assertPlain } from "./terms.ts";

const FILES = [".sonometer/projects", ".sonometer/sonometer.toml", ".sonometer/adapters"];

/** Has every role of the repository's evals ask a model that Cloudflare hosts. */
export function atCloudflare(root: string): string {
  const files = FILES.flatMap((path) =>
    path.endsWith(".toml") ? [path] : readdirSync(join(root, path)).map((it) => join(path, it)),
  );
  for (const file of files) {
    const text = readFileSync(join(root, file), "utf8");
    const changed = text
      .replaceAll('"example"', '"cloudflare"')
      .replace(/"(model-a|a-judge|an-attacker)"/g, '"@cf/example/$1"');
    writeFileSync(join(root, file), changed);
  }
  return root;
}

export const WAITS = [5_000, 10_000, 20_000, 40_000];

/** Real time, but for the waits after a refusal, which are over at once. */
export function quick(waits: number[] = []): Clock {
  return {
    now: WORLD.clock.now,
    after: (milliseconds, then) => {
      const isWait = WAITS.includes(milliseconds);
      if (isWait) waits.push(milliseconds);
      return WORLD.clock.after(isWait ? 0 : milliseconds, then);
    },
  };
}

export type Played = { exitCode: number; stdout: string; stderr: string; told: string[] };

export type How = Partial<Omit<Around, "address">> & {
  /** What is typed at the question. Nothing closes the input. */
  types?: string | null;
  models?: string[];
  clock?: Clock;
  today?: () => Date;
  /** Called with each line that is shown. */
  onTold?: (line: string) => void;
};

/** Plays it as the command does, with the terminal and the address of the test. */
export async function live(
  root: string,
  id: string,
  address: StandIn["address"],
  how: How = {},
): Promise<Played> {
  const {
    types = "yes\n",
    models = [],
    clock = quick(),
    today = WORLD.today,
    onTold,
    ...change
  } = how;
  const input = new PassThrough();
  const told: string[] = [];
  const tell = (line: string) => {
    told.push(line);
    onTold?.(line);
    if (!line.includes("\nType yes to spend")) return;
    if (types === null) input.end();
    else input.write(types);
  };
  const around: Around = {
    ...{ is: { account: "sound", token: "sound" }, signIn: SIGN_IN, address, ci: null, input },
    ...{ isTerminal: { stdin: true, stderr: true }, ...change },
  };
  const wanted = { eval: id, models };
  const world = { ...WORLD, clock, today };
  const outcome = await playLive(root, readRepository(root), wanted, tell, around, world);
  outcome.printed?.();
  const { exitCode, stdout = "", stderr = "" } = outcome;
  for (const text of [stdout, stderr, ...told]) assertPlain(text);
  return { exitCode, stdout, stderr, told };
}

/** A stand-in that answers each call as these records of a dry run have it. */
export function replaying(t: Test, lines: Line[]): Promise<StandIn> {
  const calls = lines.flatMap((it) => ("call" in it ? [it.call] : []));
  return standIn(t, (response, _, number) => {
    const call = calls[number - 1];
    if (call === undefined) return void json(response, 500, "{}");
    json(response, 200, asChat(call));
  });
}

function asChat({ model_asked, reply, tokens }: Call) {
  assert.ok(reply !== null && typeof reply === "object" && typeof tokens === "object");
  const { text, tool_calls } = reply.recorded;
  const { input, output } = tokens.recorded;
  const answer = chat(model_asked, typeof text === "object" ? text.recorded : "", input, output);
  const calls = tool_calls.map(({ id, name, arguments: given }) => ({
    ...{ id, type: "function", function: { name, arguments: given } },
  }));
  if (calls.length > 0) Object.assign(answer.choices[0]?.message ?? {}, { tool_calls: calls });
  return answer;
}

/** Nobody may find either secret in any file of the repository or in a print. */
export function assertNoSecret(root: string, played: Played, signIn: SignIn = SIGN_IN): void {
  const files = readdirSync(root, { recursive: true, withFileTypes: true });
  const texts = files
    .filter((it) => it.isFile())
    .map((it) => readFileSync(join(it.parentPath, it.name), "utf8"));
  for (const text of [...texts, played.stdout, played.stderr, ...played.told]) {
    for (const secret of [signIn.account, signIn.token]) {
      assert.ok(!text.toLowerCase().includes(secret.toLowerCase()), text.slice(0, 2_000));
    }
  }
}

export const hasResults = (root: string): boolean => existsSync(join(root, ".sonometer/results"));
