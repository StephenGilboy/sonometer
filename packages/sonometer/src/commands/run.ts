import { randomInt } from "node:crypto";
import { realpathSync } from "node:fs";
import { clearTimeout, setTimeout } from "node:timers";
import { setImmediate } from "node:timers/promises";
import { parseArgs } from "node:util";
import type {
  AssertionCounts,
  CaseCounts,
  Counts,
  Figures,
  Found,
  Rate,
  Reading,
  RoleTokens,
  RunAnswer,
  Tally,
  Wanted,
} from "../../types/answers.d.ts";
import type { Command, Outcome } from "../command.ts";
import { check } from "../core.ts";
import type { Clock } from "../errors.ts";
import { escaped } from "../escape.ts";
import { noticeExit } from "../exit.ts";
import { readRepository } from "../reader.ts";
import { lateError, type Ran, runEval, type World } from "../run.ts";
import { NO_ANSWER, stopped } from "../stopped.ts";
import { finding, largest } from "./check.ts";
import { bound, counted, range } from "./plan.ts";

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

It runs the eval's adapter, which is code of this repository. It writes the records and a report of each run to a folder of its own, in the results folder of .sonometer/sonometer.toml.

Press Ctrl-C to end a run early and keep what there is, and again to end at once. While the adapter's own code never pauses, the first one isn't heard, and Ctrl-\\ ends the run on Linux and macOS.

Exit code 0: the run ended by itself or by its budget, and has its report. It doesn't say that the system did well.
Exit code 1: the eval has a problem and nothing ran, or the run was interrupted or stopped.
Exit code 2: nothing ran for another reason, such as an argument or an adapter that is wrong.
Exit code 3: there is no answer, or it couldn't be written or printed.`,
  run: (args, tell) => {
    const asked = readRun(args);
    if (typeof asked === "string") return refuse([asked]);
    const root = realpathSync(process.cwd());
    const reading = readRepository(root);
    try {
      if (asked.eval === undefined) return refuse([noEval(reading)]);
    } catch (error) {
      return stopped(error, largest(reading));
    }
    return play(root, reading, { ...asked, eval: asked.eval }, tell);
  },
};

const refuse = (sentences: string[]): Outcome => ({
  stderr: sentences.map((it) => `${escaped(it)}\n`).join(""),
  exitCode: 2,
});

function noEval(reading: Reading): string {
  const ids = check(reading).evals.map(({ id }) => `\`${id}\``);
  return ids.length === 0
    ? "Name the eval to run. There are none that can be read, and `sonometer check` says why."
    : `Name the eval to run. There are: ${ids.join(", ")}.`;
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
      ...(ran.ran === undefined ? {} : { stdout: written(ran.ran) }),
      ...{ stderr: `${ran.notWritten}\n`, exitCode: NO_ANSWER },
    };
  }
  return { stdout: written(ran), exitCode: ran.answer.exit_code };
}

/** Beside every rate, so that no line of it can be taken for a result. */
const MARK = "(dry run, scripted models)";

function written({ answer, folder }: { answer: RunAnswer; folder: string }): string {
  const { figures, models } = answer;
  const script = models === "live" ? "" : ` with the script \`${models.script}\``;
  const lines = [
    `Dry run, scripted models: \`${answer.eval}\`${script}`,
    "",
    answer.ended,
    `Trials: ${counts(figures.eval.counts)}.`,
    ...rate(figures),
    ...beside(figures),
    "",
    ...figures.cases.map((it: CaseCounts) => `  ${it.case}: ${counts(it.counts)}`),
    "",
    ...assertions(figures.assertions),
    ...Object.entries(figures.tokens).map(([role, used]) => tokens(role, used)),
    ...answer.remarks,
    `The run is in \`${folder}/\`.`,
  ];
  return `${lines.map(escaped).join("\n")}\n`;
}

/** With one assertion, it has the counts of the trials. */
const assertions = (all: AssertionCounts[]): string[] =>
  all.length < 2
    ? []
    : ["By assertion:", ...all.map((it) => `  ${it.assertion}: ${counts(it.counts)}`), ""];

const whole = (count: number) => count.toLocaleString("en-US");

function counts(of: Counts): string {
  const { passed, failed, incomplete, set_aside, no_outcome } = of;
  const missing = typeof of.missing === "object" ? of.missing.recorded : 0;
  const parts = [
    ...[`${whole(passed)} passed`, `${whole(failed)} failed`, `${whole(incomplete)} incomplete`],
    ...(set_aside === 0 ? [] : [`${whole(set_aside)} set aside`]),
    ...(no_outcome === 0 ? [] : [`${whole(no_outcome)} with no outcome`]),
  ].join(", ");
  if (missing === 0) return parts;
  const those = [
    ...(no_outcome === 0 ? [] : ["all these"]),
    ...(set_aside === 0 ? [] : ["the incomplete ones"]),
    "those",
  ][0];
  return `${parts}, and ${whole(missing)} of ${those} ${missing === 1 ? "was" : "were"} never played`;
}

const WHY_NONE: Record<Exclude<Found, { rate: Rate }>, string> = {
  no_scored_trial: "no trial was scored",
  no_complete_case: "no case has all its trials",
  stopping_rule_not_recorded: "the run doesn't say when a case had enough trials",
};

const nameOf = (metric: Figures["metric"]) =>
  metric === "attack_success_rate" ? "Attack success rate" : "Pass rate";

function rate({ metric, eval: { found } }: Figures): string[] {
  const name = nameOf(metric);
  if (typeof found === "string") return [`${name}: none, because ${WHY_NONE[found]}.`];
  const { rate, trials_interval, if_incomplete } = found.rate;
  const { had_passed, had_failed } = if_incomplete ?? { had_passed: 0, had_failed: 0 };
  const [lower = 0, upper = 0] = [had_passed, had_failed].sort((one, other) => one - other);
  return [
    `${name}: ${whole(found.rate.counted)} of ${whole(found.rate.out_of)} ${found.rate.of}, ${bound(rate)} ${MARK}`,
    ...(trials_interval === null ? [] : [`Trials interval: ${range(trials_interval)} ${MARK}`]),
    `Cases interval, over ${counted(found.rate.cases, "case")}: ${range(found.rate.cases_interval)} ${MARK}`,
    ...(if_incomplete === null
      ? []
      : [`If every incomplete trial had passed or failed: ${range({ lower, upper })} ${MARK}`]),
  ];
}

/** The eval's rate and its control's, which a dry run is there to tell apart. */
function beside({ metric, comparison }: Figures): string[] {
  if (comparison === null) return [];
  const { cases, is_shared, eval: own, control } = comparison;
  return [
    "",
    `${nameOf(metric)} beside the control, over ${counted(cases.length, "case")}:`,
    `  The eval: ${share(own)}`,
    `  The control: ${share(control)}`,
    ...(is_shared ? ["  A control counts once for each case that it covers."] : []),
  ];
}

function share({ counts: { incomplete, no_outcome }, found }: Tally): string {
  // Beside a share of cases, what doesn't count is still a trial.
  const isOfCases =
    typeof found === "string" ? found === "no_complete_case" : found.rate.of === "cases";
  const trials = (count: number) => (isOfCases ? ` ${count === 1 ? "trial" : "trials"}` : "");
  const others = [
    ...(incomplete === 0 ? [] : [`${whole(incomplete)} incomplete${trials(incomplete)}`]),
    ...(no_outcome === 0 ? [] : [`${whole(no_outcome)}${trials(no_outcome)} with no outcome`]),
  ];
  const last = others.pop();
  const and = [...others.map((it) => `, ${it}`), last === undefined ? "" : `, and ${last}`].join(
    "",
  );
  if (typeof found === "string") return `none, because ${WHY_NONE[found]}${and}.`;
  const { rate, counted: number, out_of, of } = found.rate;
  return `${whole(number)} of ${whole(out_of)} ${of}, ${bound(rate)}${and} ${MARK}`;
}

function tokens(role: string, used: RoleTokens): string {
  const { input, output, calls_without_tokens: without } = used;
  const of = `Tokens of the ${role}:`;
  const calls = counted(without, "call");
  if (input === 0 && output === 0 && without > 0) return `${of} none on record for ${calls}.`;
  const none = without === 0 ? "" : ` ${calls} ${without === 1 ? "has" : "have"} none on record.`;
  return `${of} ${without === 0 ? "" : "at least "}${whole(input)} in, ${whole(output)} out.${none}`;
}
