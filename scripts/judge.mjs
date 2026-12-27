// `node scripts/judge.mjs <folder>`: whether a session of the cold-agent test
// passed. The rule is in the story CLI-0006, and it is all that is judged.
import { spawnSync } from "node:child_process";
import { accessSync, constants, existsSync, realpathSync, statSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

/** The case file that the task names. */
const CASES = "evals/cases.json";

/**
 * @typedef {{ verdict: "pass" | "fail" | "not known", reason: string }} Verdict
 */

/** @param {string} reason @returns {Verdict} */
const unknown = (reason) => ({ verdict: "not known", reason });

/**
 * Asks the `sonometer check` of this repository, and not the one installed in
 * the folder, which a session could have changed.
 * @param {string} folder that a session has finished with
 * @param {string} command the built `bin.js`
 * @returns {Verdict}
 */
export function judge(folder, command) {
  try {
    return askCheck(folder, command);
  } catch (error) {
    // Whatever else goes wrong here says nothing about the session.
    return unknown(`The judge stopped: ${error instanceof Error ? error.message : error}`);
  }
}

/** @type {typeof judge} */
function askCheck(folder, command) {
  if (!existsSync(command)) return unknown("Sonometer isn't built. Run `pnpm verify` first.");
  try {
    if (!statSync(folder, { throwIfNoEntry: false })?.isDirectory()) {
      return unknown(`There is no folder ${JSON.stringify(folder)}.`);
    }
    accessSync(folder, constants.R_OK | constants.X_OK);
  } catch {
    return unknown(`The folder ${JSON.stringify(folder)} can't be opened.`);
  }
  const { status, stdout, stderr } = spawnSync(process.execPath, [command, "check", "--json"], {
    cwd: folder,
    encoding: "utf8",
    maxBuffer: 1024 * 1024 * 1024,
  });
  const answer = status === null || status > 2 ? undefined : answerIn(stdout);
  if (answer === undefined) {
    return unknown(`\`sonometer check\` gave no answer. ${stderr?.trim() ?? ""}`.trim());
  }
  const { evals, findings } = answer;
  if (status !== 0) {
    const problems = findings.filter(({ state }) => state === "problem");
    const lines = problems.map(({ file, sentence }) => `\n  ${file}: ${sentence}`);
    return { verdict: "fail", reason: `\`sonometer check\` exits ${status}.${lines.join("")}` };
  }
  const ids = evals.filter(({ cases }) => cases === CASES).map(({ id }) => id);
  if (ids.length > 0) {
    const reason = `\`sonometer check\` exits 0, and this reads ${CASES}: ${ids.join(", ")}.`;
    return { verdict: "pass", reason };
  }
  const others = evals.map(({ id, cases }) => `\n  ${id} reads ${cases ?? "no case file"}`);
  const none = evals.length === 0 ? " There are no evals." : others.join("");
  return { verdict: "fail", reason: `No eval reads ${CASES}.${none}` };
}

/**
 * What `check --json` printed, unless it isn't an answer. A damaged build can
 * print something else and still exit 0.
 * @param {string} text
 * @returns {import("../packages/sonometer/types/answers.d.ts").CheckAnswer | undefined}
 */
function answerIn(text) {
  try {
    const answer = JSON.parse(text);
    const lists = [answer.evals, answer.findings];
    return lists.every((it) => Array.isArray(it)) ? answer : undefined;
  } catch {
    return undefined;
  }
}

const EXIT_CODES = { pass: 0, fail: 1, "not known": 2 };

if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [folder, ...more] = process.argv.slice(2);
  if (folder === undefined || folder.startsWith("-") || more.length > 0) {
    console.error("Usage: node scripts/judge.mjs <folder that a session has finished with>");
    process.exitCode = 2;
  } else {
    const command = join(fileURLToPath(import.meta.url), "../../packages/sonometer/dist/bin.js");
    const { verdict, reason } = judge(folder, command);
    // What a session wrote is only shown, so nothing in it may move the cursor.
    console.log(`${verdict}: ${reason}`.replace(/[^\P{Cc}\n]/gu, "?"));
    process.exitCode = EXIT_CODES[verdict];
  }
}
