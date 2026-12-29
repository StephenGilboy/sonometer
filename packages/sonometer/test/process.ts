// Test help: a process of its own, for errors that nobody catches. In the
// process of a test, the test runner would take them for its own.
import { spawnSync } from "node:child_process";
import { join } from "node:path";

/** Runs a script with what loads and plays an adapter at hand. */
export function inAProcess(root: string, script: string) {
  const at = (path: string) => JSON.stringify(join(import.meta.dirname, path));
  const code = `import { loadAdapter } from ${at("../src/adapter.ts")};
import { inPiece, withAdapterErrors } from ${at("../src/errors.ts")};
import { playTrial } from ${at("../src/play.ts")};
import { readRepository } from ${at("../src/reader.ts")};
import { setTimeout as wait } from "node:timers/promises";
const root = ${JSON.stringify(root)};
const clock = {
  now: () => performance.now(),
  after(ms, then) { const timer = setTimeout(then, ms); return () => clearTimeout(timer); },
};
const late = (error) => console.log("late", String(error));
const load = () => loadAdapter(root, readRepository(root), "the-chat/planted-text", clock);
${script}`;
  const args = ["--input-type=module", "--eval", code];
  const { stdout, stderr, status } = spawnSync(process.execPath, args, {
    ...{ encoding: "utf8", timeout: 30_000 },
  });
  return { stdout, stderr, status };
}
