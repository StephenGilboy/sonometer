import type { Interval, Reply } from "../../types/answers.d.ts";
import { type Arguments, readArguments } from "../arguments.ts";
import type { Command, Outcome } from "../command.ts";
import { casesNeeded, plannedIntervals } from "../core.ts";

/** Each argument that takes a number, with one to show as an example. */
const EXAMPLES = { cases: 5, trials: 4, rate: 0.2, width: 25 };

type Question = Arguments<keyof typeof EXAMPLES>;

const CONFIDENCE =
  "A confidence interval is the range of true rates that fit a result, worked out so that it holds the true rate at least 95 times in 100.";

export const plan: Command = {
  summary: "Say how much some cases would tell you, or how many you need",
  help: `Usage: sonometer plan --cases <n> --trials <n> [--rate <n>] [--json]
       sonometer plan --width <n> [--json]

  --cases   The number of cases
  --trials  The number of trials for each case
  --rate    The rate you expect, from 0 to 1. Without it, the answer is for when no trial fails
  --width   How wide the cases interval may be, in percentage points, to see how many cases you need
  --json    Print the answer as JSON

Exit code 0: there is an answer.
Exit code 2: an argument is missing or wrong.
Exit code 3: the answer couldn't be worked out or printed.`,
  run: (args) => {
    const question = readArguments("plan", args, EXAMPLES);
    return typeof question === "string" ? refuse(question) : ask(question);
  },
};

const refuse = (sentence: string): Outcome => ({ stderr: `${sentence}\n`, exitCode: 2 });

function ask({ json, cases, trials, rate, width }: Question): Outcome {
  if (width !== undefined) {
    if (cases !== undefined || trials !== undefined || rate !== undefined) {
      return refuse("--width can't be combined with --cases, --trials or --rate.");
    }
    return tell(casesNeeded(width), json, (answer) => [
      `If no trial fails, you need ${counted(answer.cases_needed, "case")} for a cases interval ${counted(answer.width, "percentage point")} wide or narrower.`,
      "",
      CONFIDENCE,
      "The cases interval counts each case once, so more trials of the same cases don't narrow it.",
      "It doesn't cover cases unlike the ones you test.",
    ]);
  }
  if (cases !== undefined && trials !== undefined) {
    return tell(plannedIntervals(cases, trials, rate), json, (answer) => [
      rate === undefined
        ? "If no trial fails, the true share of trials that fail could still be:"
        : `If the rate comes out at ${percentage(answer.rate)}:`,
      "",
      `  Trials interval  ${range(answer.trials_interval)}`,
      `  Cases interval   ${range(answer.cases_interval)}`,
      "",
      CONFIDENCE,
      "The trials interval is right if repeated trials of a case are independent, and the cases interval is right if they always agree, so the right width is usually between the two.",
      "Neither interval covers cases unlike the ones you test.",
    ]);
  }
  if (cases !== undefined) {
    return refuse("--cases needs --trials too, which is the number of trials for each case.");
  }
  if (trials !== undefined) {
    return refuse("--trials needs --cases too, which is the number of cases.");
  }
  if (rate !== undefined) return refuse("--rate needs --cases and --trials too.");
  return refuse(
    "Give --cases and --trials to see how much you would know, or --width to see how many cases you need.",
  );
}

function tell<T>(reply: Reply<T>, json: boolean, lines: (answer: T) => string[]): Outcome {
  if ("refused" in reply) return refuse(reply.refused);
  const text = json ? JSON.stringify(reply.answer) : lines(reply.answer).join("\n");
  return { stdout: `${text}\n`, exitCode: 0 };
}

export const counted = (count: number, one: string) =>
  `${count.toLocaleString("en-US", { maximumFractionDigits: 100 })} ${one}${count === 1 ? "" : "s"}`;

/** It multiplies the decimal digits, so 0.07 is 7% and not 7.000000000000001%. */
const percentage = (share: number, places?: number) =>
  share.toLocaleString("en-US", {
    style: "percent",
    minimumFractionDigits: places ?? 0,
    maximumFractionDigits: places ?? 100,
  });

/** One decimal place, unless the bound is exactly 0 or 1. */
export const bound = (share: number) => percentage(share, share === 0 || share === 1 ? 0 : 1);

export const range = ({ lower, upper }: Interval) => `${bound(lower)} to ${bound(upper)}`;
