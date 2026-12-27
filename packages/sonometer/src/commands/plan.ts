import { parseArgs } from "node:util";
import type { Interval, Reply } from "../../types/answers.d.ts";
import type { Command, Outcome } from "../command.ts";
import { casesNeeded, plannedIntervals } from "../core.ts";

/** Each argument that takes a number, with one to show as an example. */
const EXAMPLES = { cases: 5, trials: 4, rate: 0.2, width: 25 };

type Name = keyof typeof EXAMPLES;
type Question = { json: boolean } & { [name in Name]?: number };

const CONFIDENCE =
  "A confidence interval is the range of true rates that fit a result, worked out so that it holds the true rate at least 95 times in 100.";

export const plan: Command = {
  summary: "Say how much some cases would tell you, or how many you need",
  run: (args) => {
    const question = read(args);
    return typeof question === "string" ? refuse(question) : ask(question);
  },
};

const refuse = (sentence: string): Outcome => ({ stderr: `${sentence}\n`, exitCode: 2 });

/** The question the arguments ask, or the sentence that says what is wrong. */
function read(args: string[]): Question | string {
  const { tokens } = parseArgs({
    args,
    options: {
      cases: { type: "string" },
      trials: { type: "string" },
      rate: { type: "string" },
      width: { type: "string" },
      json: { type: "boolean" },
    },
    // Then it reports everything it was given, and judges nothing.
    strict: false,
    allowPositionals: true,
    tokens: true,
  });
  const question: Question = { json: false };
  const seen = new Set<string>();
  for (const token of tokens) {
    if (token.kind === "option-terminator") return unknown("--");
    if (token.kind === "positional") return unknown(token.value);
    const { name, rawName, value } = token;
    if (name !== "json" && !isName(name)) return unknown(rawName);
    if (seen.has(name)) return `${rawName} is given more than once.`;
    seen.add(name);
    if (name === "json") {
      if (value !== undefined) return "--json takes no value.";
      question.json = true;
      continue;
    }
    const number = decimal(value);
    if (number === undefined) return `${rawName} needs a number, such as ${EXAMPLES[name]}.`;
    question[name] = number;
  }
  return question;
}

const unknown = (arg: string) =>
  `sonometer plan doesn't know "${arg}", only --cases, --trials, --rate, --width and --json.`;

const isName = (name: string): name is Name => Object.hasOwn(EXAMPLES, name);

/** Whether the text is a number is settled here. Whether it makes sense isn't. */
function decimal(text = ""): number | undefined {
  const number = /^[+-]?(\d+\.?\d*|\.\d+)(e[+-]?\d+)?$/i.test(text) ? Number(text) : Infinity;
  return Number.isFinite(number) ? number : undefined;
}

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

const counted = (count: number, one: string) =>
  `${count.toLocaleString("en-US", { maximumFractionDigits: 100 })} ${one}${count === 1 ? "" : "s"}`;

/** It multiplies the decimal digits, so 0.07 is 7% and not 7.000000000000001%. */
const percentage = (share: number, places?: number) =>
  share.toLocaleString("en-US", {
    style: "percent",
    minimumFractionDigits: places ?? 0,
    maximumFractionDigits: places ?? 100,
  });

/** One decimal place, unless the bound is exactly 0 or 1. */
const bound = (share: number) => percentage(share, share === 0 || share === 1 ? 0 : 1);

const range = ({ lower, upper }: Interval) => `${bound(lower)} to ${bound(upper)}`;
