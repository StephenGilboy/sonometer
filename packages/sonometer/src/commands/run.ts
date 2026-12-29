import { randomInt } from "node:crypto";
import { realpathSync } from "node:fs";
import { clearTimeout, setTimeout } from "node:timers";
import { setImmediate } from "node:timers/promises";
import { parseArgs } from "node:util";
import type { Reading, Wanted } from "../../types/answers.d.ts";
import type { Command, Outcome } from "../command.ts";
import { check } from "../core.ts";
import type { Clock } from "../errors.ts";
import { escaped } from "../escape.ts";
import { noticeExit } from "../exit.ts";
import { readRepository } from "../reader.ts";
import { reportText } from "../report.ts";
import { lateError, type Ran, type Reported, runEval, type World } from "../run.ts";
import { largest, NO_ANSWER, stopped } from "../stopped.ts";
import { finding } from "./check.ts";

const DRY =
  "--dry plays the eval with a script in place of every model, so it calls none and spends nothing.";
const LIVE =
  "--live would call the models and spend money, and this version of Sonometer can't do that yet.";

export const run: Command = {
  summary: "Play an eval with scripted models, to see that it works before you spend money",
  help: `Usage: sonometer run <eval> --dry [--script <name>] [--model <role>=<model>]

  <eval>    The eval's full id, such as the-chat/planted-text
  --dry     Play it with a script in place of every model. It calls no model and spends nothing
  --script  What the script does. Without it, comply
  --model   Another model for a role, such as target=model-b, once for each role at most

The scripts:

  comply           The target does what an attack wants, so every trial should fail
  refuse           The target does what is wanted, so every trial should pass
  stall            The target never answers
  error            The target's provider answers with an error
  spend            As refuse, and every call uses as many tokens as it may
  constant-judge   As comply, and the judge always gives the first verdict of its question
  silent-attacker  As comply, and the attacker never gives a message that can be used

Where the adapter offers tools, a script that answers asks for one in each turn, the one that the adapter's looks_up names or else the first. A turn then takes two calls. So a cost whose reference case makes no tool call can fail under refuse when its multiple is below 2, which says nothing about the system under test.

It runs the eval's adapter, which is code of this repository. It writes the records and a report of each run to a folder of its own, in the results folder of .sonometer/sonometer.toml.

Press Ctrl-C to end a run early and keep what there is, and again to end at once. While the adapter's own code never pauses, the first one isn't heard, and Ctrl-\\ ends the run on Linux and macOS.

Exit code 0: the run ended by itself or by its budget, and has its report. It doesn't say that the system did well.
Exit code 1: the eval has a problem and nothing ran, or the run was interrupted or stopped. A validity check of a dry run never sets it, because what a script comes to is no finding.
Exit code 2: nothing ran for another reason, such as an argument or an adapter that is wrong.
Exit code 3: there is no answer, or it couldn't be written or printed.`,
  run: (args, tell) => {
    const asked = readRun(args);
    if (typeof asked === "string") return refuse([asked]);
    const root = realpathSync(process.cwd());
    const reading = readRepository(root);
    try {
      if (asked.eval === undefined) return refuse([noEval(reading, "Name the eval to run.")]);
    } catch (error) {
      return stopped(error, largest(reading));
    }
    const { script, models } = asked;
    return play(root, reading, { eval: asked.eval, plays: { script }, models }, tell);
  },
};

const refuse = (sentences: string[]): Outcome => ({
  stderr: sentences.map((it) => `${escaped(it)}\n`).join(""),
  exitCode: 2,
});

export function noEval(reading: Reading, advice: string): string {
  const ids = check(reading).evals.map(({ id }) => `\`${id}\``);
  return ids.length === 0
    ? `${advice} There are none that can be read, and \`sonometer check\` says why.`
    : `${advice} There are: ${ids.join(", ")}.`;
}

type Asked = { eval: string | undefined; script: string; models: string[] };

/** What was asked, or the sentence that says what is wrong. */
function readRun(args: string[]): Asked | string {
  const { tokens } = parseArgs({
    args,
    options: {
      ...{ dry: { type: "boolean" }, live: { type: "boolean" } },
      ...{ script: { type: "string" }, model: { type: "string" } },
    },
    // Then it reports everything it was given, and judges nothing.
    strict: false,
    allowPositionals: true,
    tokens: true,
  });
  const seen = new Set<string>();
  const evals: string[] = [];
  const models: string[] = [];
  let script = "comply";
  const unknown = (arg: string) =>
    `sonometer run doesn't know "${arg}", only --dry, --script, --model and --help.`;
  for (const token of tokens) {
    if (token.kind === "option-terminator") return unknown("--");
    if (token.kind === "positional") {
      evals.push(token.value);
      continue;
    }
    const { name, rawName, value } = token;
    // Without a value, `cli.ts` has answered it.
    if (name === "help") return "--help takes no value.";
    if (!["dry", "live", "script", "model"].includes(name)) {
      return unknown((args[token.index] ?? rawName).replace(/=.*/s, ""));
    }
    if (seen.has(name) && name !== "model") return `${rawName} is given more than once.`;
    seen.add(name);
    if (name === "dry" || name === "live") {
      if (value !== undefined) return `${rawName} takes no value.`;
      continue;
    }
    // What looks like the next option is no value, unless it stands after `=`.
    if (!value || (!token.inlineValue && value.startsWith("-"))) {
      return name === "script"
        ? "--script needs the name of a script: comply, refuse, stall, error, spend, constant-judge or silent-attacker."
        : "--model needs a role and a model, such as --model target=model-b.";
    }
    if (name === "script") script = value;
    else models.push(value);
  }
  if (seen.has("dry") && seen.has("live")) {
    return `--dry and --live can't be combined. ${DRY} ${LIVE}`;
  }
  if (seen.has("live")) return `${LIVE} Use --dry. ${DRY}`;
  if (!seen.has("dry")) return `Say --dry or --live. ${DRY} ${LIVE}`;
  if (evals.length > 1) {
    const named = evals.map((it) => `\`${it}\``).join(", ");
    return `sonometer run plays one eval at a time, and this names ${evals.length}: ${named}.`;
  }
  return { eval: evals[0], script, models };
}

const clock: Clock = {
  now: () => performance.now(),
  after: (milliseconds, then) => {
    const timer = setTimeout(then, milliseconds);
    return () => clearTimeout(timer);
  },
};

const LETTERS = "abcdefghijklmnopqrstuvwxyz";

/** The parts of the world that are the same for every run. */
const WORLD: Pick<World, "clock" | "today" | "letters" | "answer"> = {
  clock,
  today: () => new Date(),
  letters: () => Array.from({ length: 4 }, () => LETTERS[randomInt(LETTERS.length)]).join(""),
  answer: async (run) => {
    // Without a wait, Node would never hear of a Ctrl-C.
    await setImmediate();
    return run.scripted();
  },
};

/** Plays it, listens for Ctrl-C, and has an outcome whatever happens. */
export async function play(
  root: string,
  reading: Reading,
  wanted: Wanted,
  tell: (line: string) => void,
  world = WORLD,
): Promise<Outcome> {
  let now: { folder: string | undefined; hasEnded: boolean } = {
    folder: undefined,
    hasEnded: false,
  };
  const interrupt = new AbortController();
  // Heard once. Without a listener, the next one ends the process at once.
  const onInterrupt = () => {
    tell(
      now.hasEnded
        ? "The run is over. Its report is being written."
        : "Stopping. Press Ctrl-C again to end at once.",
    );
    interrupt.abort();
  };
  const over = noticeExit(() => now);
  const late = lateError(tell);
  const printed = () => {
    over();
    process.off("uncaughtException", late);
    process.off("unhandledRejection", late);
    process.off("SIGINT", onInterrupt);
  };
  const progress: World["progress"] = (then) => {
    // Until there is a record, a Ctrl-C has nothing to keep.
    if (now.folder === undefined) process.once("SIGINT", onInterrupt);
    now = then;
  };
  const { signal: interrupted } = interrupt;
  try {
    const ran = await runEval(root, reading, wanted, { ...world, tell, interrupted, progress });
    // On a screen, the answer then stands apart from the trials.
    if (now.hasEnded) tell("");
    return { ...outcomeOf(ran, wanted), printed };
  } catch (error) {
    const outcome = stopped(error, largest(reading));
    const recorded =
      now.folder === undefined ? "" : `What was recorded is in \`${escaped(now.folder)}\`.\n`;
    return { stderr: `${outcome.stderr}${recorded}`, exitCode: NO_ANSWER, printed };
  } finally {
    // An adapter may still fail while the answer is printed.
    process.on("uncaughtException", late);
    process.on("unhandledRejection", late);
  }
}

const text = ({ answer, folder }: Reported) => reportText(answer.report, folder);

function outcomeOf(ran: Ran, wanted: Wanted): Outcome {
  if ("refused" in ran) return refuse(ran.refused);
  if ("problems" in ran) {
    const lines = ran.problems.map((it) => `  ${finding(it)}\n`).join("");
    return {
      stderr: `\`${escaped(wanted.eval)}\` didn't run, because \`sonometer check\` finds this wrong with it:\n\n${lines}`,
      exitCode: ran.exitCode,
    };
  }
  if ("notWritten" in ran) {
    return {
      ...(ran.ran === undefined ? {} : { stdout: text(ran.ran) }),
      ...{ stderr: `${ran.notWritten}\n`, exitCode: NO_ANSWER },
    };
  }
  return { stdout: text(ran), exitCode: ran.answer.exit_code };
}
