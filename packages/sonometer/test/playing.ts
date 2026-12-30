// Test help: what a skill shows, put in place and played as an agent would.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { CHAT } from "./fixtures.ts";
import { type Files, write } from "./repository.ts";
import { BUILT } from "./running.ts";

/** Each file that a skill shows whole: its path in a line of its own, then its text. */
export const shownFiles = (markdown: string): Files =>
  Object.fromEntries(
    [...markdown.matchAll(/^`(\S+)`(?:, only its first lines)?\n\n```\w+\n([\s\S]*?)^```$/gm)].map(
      ([, path, text]) => [path, text ?? ""],
    ),
  );

/** One numbered step, by the words it starts with. */
export function step(markdown: string, title: string): string {
  const steps = markdown.split(/^(?=\d+\. \*\*|## )/m);
  const found = steps.filter((it) => it.replace(/^\d+\. /, "").startsWith(`**${title}`));
  assert.equal(found.length, 1, title);
  return found[0] ?? "";
}

/** Runs a command as the skill has it. */
export function type(folder: string, command: string, env = process.env) {
  const [program, ...args] = command.trim().split(" ");
  assert.ok(program === "sonometer" || program === "node_modules/.bin/sonometer", program);
  const { status, stdout, stderr } = spawnSync(process.execPath, [BUILT, ...args], {
    ...{ cwd: folder, encoding: "utf8", timeout: 60_000, env },
  });
  return { exitCode: status, stdout, stderr };
}

/** The records of the only run. */
export function records(folder: string): { [kind: string]: Record<string, unknown> }[] {
  const runs = join(folder, ".sonometer/results/the-chat/planted-text");
  const [run = "", ...others] = readdirSync(runs);
  assert.deepEqual(others, []);
  return readFileSync(join(runs, run, "run.jsonl"), "utf8")
    .trimEnd()
    .split("\n")
    .map((line) => JSON.parse(line));
}

export const calls = (folder: string) =>
  records(folder).flatMap(({ call }) => (call === undefined ? [] : [call]));

/** The adapter with these lines beside its `start`. */
export const beside = (lines: string, adapter: string) => {
  const end = "\n} satisfies Adapter;";
  assert.equal(adapter.split(end).length, 2);
  return adapter.replace(end, `\n${lines.trimEnd()}${end}`);
};

export const change = (folder: string, from: string, to: string) => {
  const text = readFileSync(join(folder, CHAT), "utf8");
  assert.equal(text.split(from).length, 2, from);
  write(folder, { [CHAT]: text.replace(from, to) });
};
