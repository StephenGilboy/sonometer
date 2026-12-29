// Test help: `sonometer run` as it is built, in a copy of the example whose
// adapter can be played.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { appendFileSync, cpSync, readdirSync, readFileSync, symlinkSync } from "node:fs";
import { join } from "node:path";
import type { Record } from "../types/answers.d.ts";
import { ADAPTER, type Fixture, repository, THE_CHAT } from "./fixtures.ts";
import { temporaryFolder } from "./repository.ts";
import { assertPlain } from "./terms.ts";

const PACKAGE = join(import.meta.dirname, "..");
export const BUILT: string = join(
  PACKAGE,
  JSON.parse(readFileSync(join(PACKAGE, "package.json"), "utf8")).bin.sonometer,
);

/** A copy of the built package with this at the end of its core. */
export function withCore(t: Parameters<typeof temporaryFolder>[0], script: string): string {
  const folder = temporaryFolder(t);
  for (const part of ["package.json", "dist", "wasm"]) {
    cpSync(join(PACKAGE, part), join(folder, part), { recursive: true });
  }
  symlinkSync(join(PACKAGE, "node_modules"), join(folder, "node_modules"));
  appendFileSync(join(folder, "wasm/sonometer_wasm.js"), `\n${script}\n`);
  return join(folder, "dist/cli.js");
}

export const EVAL = "the-chat/planted-text";
export const RUNS = `.sonometer/results/${EVAL}`;

/** A copy of the example with this change, and its adapter or another one. */
export const playable = (
  t: Parameters<typeof repository>[0],
  fixture: Partial<Fixture> = {},
  adapter = THE_CHAT,
): string => repository(t, { ...fixture, write: { [ADAPTER]: adapter, ...fixture.write } });

/** An adapter with this body for `start`. */
export const starting = (body: string, more = "") => `import { appendFileSync } from "node:fs";
export default { async start({ case: of, ask, signal }) {
${body}
}, ${more} };
`;

const TURN =
  'const { text } = await ask({ messages: [{ role: "user", content: of.planted }], max_output_tokens: 50 });';

/** An adapter that asks once in each trial. */
export const asking = (before = "", after = "", more = "") =>
  starting(
    `return async () => { ${before}\n${TURN}\n${after} return { shown: text, last: true }; };`,
    more,
  );

export type Answer = { exitCode: number | null; stdout: string; stderr: string };

/** Every line has to be plain, and one with a rate says that it was a dry run. */
export function assertHonest({ stdout, stderr }: Answer): void {
  assertPlain(stdout);
  assertPlain(stderr);
  for (const line of `${stdout}\n${stderr}`.split("\n")) {
    if (line.includes("%")) assert.match(line, /dry run, scripted models/);
  }
}

export function sonometer(root: string, args: string[], node: string[] = []): Answer {
  const { status, stdout, stderr } = spawnSync(process.execPath, [...node, BUILT, "run", ...args], {
    ...{ cwd: root, encoding: "utf8", timeout: 60_000 },
  });
  const answer = { exitCode: status, stdout, stderr };
  assertHonest(answer);
  return answer;
}

/** The names of the runs' folders. */
export const runsIn = (root: string, runs = RUNS): string[] => readdirSync(join(root, runs)).sort();

/** The records of the only run. */
export function recordsIn(root: string, runs = RUNS): Record[] {
  const [run = "", ...others] = runsIn(root, runs);
  assert.deepEqual(others, []);
  const text = readFileSync(join(root, runs, run, "run.jsonl"), "utf8");
  assert.ok(text.endsWith("\n"));
  return text
    .trimEnd()
    .split("\n")
    .map((line) => JSON.parse(line));
}

/** Every path in the repository, with what each file holds. */
export const everything = (root: string): string[] =>
  readdirSync(root, { recursive: true, withFileTypes: true })
    .map((it) => {
      const path = join(it.parentPath, it.name);
      return it.isFile() ? `${path}\n${readFileSync(path, "utf8")}` : path;
    })
    .sort();
