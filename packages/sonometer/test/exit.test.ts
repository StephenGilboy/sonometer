// An exit that Sonometer didn't ask for, and code that blocks past its time.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { join } from "node:path";
import { test } from "node:test";
import { runPiece } from "../src/errors.ts";
import { assertPlain } from "./terms.ts";

function ending(code: string) {
  const from = JSON.stringify(join(import.meta.dirname, "../src/exit.ts"));
  const script = `import { noticeExit } from ${from};
let progress = { folder: undefined, hasEnded: false };
const over = noticeExit(() => progress);
${code}`;
  const args = ["--input-type=module", "--eval", script];
  const { status, stderr } = spawnSync(process.execPath, args, { encoding: "utf8" });
  return { status, stderr };
}

test("an exit that nobody asked for has exit code 3 and a sentence", () => {
  const recorded = `progress = { folder: "runs/a\\u001b[2J", hasEnded: false };`;
  const start = "The adapter ended Sonometer before";
  const advice = "such as with `process.exit()`. Take that out.";
  for (const [code, sentence] of [
    ["process.exit();", `${start} the run was over, ${advice} Nothing was recorded.\n`],
    ["process.exit(0);", `${start} the run was over, ${advice} Nothing was recorded.\n`],
    [
      `${recorded} process.exit(7);`,
      `${start} the run was over, ${advice} What was recorded is in \`runs/a\\u{1b}[2J\`.\n`,
    ],
    [
      `progress = { folder: "runs/a", hasEnded: true }; process.exitCode = 1; process.exit();`,
      `${start} its report was printed, ${advice} What was recorded is in \`runs/a\`.\n`,
    ],
  ] as const) {
    assert.deepEqual(ending(code), { status: 3, stderr: sentence });
    assertPlain(sentence);
  }
  assert.deepEqual(ending("over(); process.exit(0);"), { status: 0, stderr: "" });
  assert.deepEqual(ending("over(); process.exitCode = 1;"), { status: 1, stderr: "" });
});

test("code that never pauses is too long as well", async () => {
  let time = 1000;
  const clock = { now: () => time, after: () => () => {} };
  const taking = (milliseconds: number) =>
    runPiece(clock, 2, () => {
      time += milliseconds;
      return "done";
    });
  assert.equal(await taking(2000), "too_long");
  assert.deepEqual(await taking(1999), { gave: "done" });
});
