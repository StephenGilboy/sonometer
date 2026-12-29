import { realpathSync } from "node:fs";
import { parseArgs } from "node:util";
import type { Reading } from "../../types/answers.d.ts";
import type { Command, Outcome } from "../command.ts";
import { mayReport } from "../core.ts";
import { escaped, json } from "../escape.ts";
import { readRepository } from "../reader.ts";
import { reportText } from "../report.ts";
import { type Asked, type Handed, reportOf } from "../runs.ts";
import { largest, stopped } from "../stopped.ts";
import { noEval } from "./run.ts";

export const report: Command = {
  summary: "Say what a run of an eval found, and how much weight it can bear",
  help: `Usage: sonometer report <eval> [--run <id>] [--json]

  <eval>  The eval's full id, such as the-chat/planted-text
  --run   The id of one run, which is the name of its folder. Without it, the newest live run with the models and parameters of the definition
  --json  Print the report as JSON

It works the report out anew from the records of the run, and compares what was run with the definition of today. It reads the eval's adapter and never runs it, changes nothing, and calls no model. No report holds what was said in a run.

Exit code 0: there is a report, and no validity check of it is a problem.
Exit code 1: there is a report, and a validity check of it is a problem. A dry run never sets this, because what a script comes to is no finding.
Exit code 2: there is no such run, it can't be read, or an argument is wrong.
Exit code 3: there is no answer.`,
  run: (args) => {
    const asked = readReport(args);
    if (typeof asked === "string") return refuse([asked]);
    const root = realpathSync(process.cwd());
    const reading = readRepository(root);
    const handed: Handed = {};
    try {
      const { id } = asked;
      if (id === undefined) return refuse([noEval(reading, "Name the eval to report on.")]);
      return answer(root, reading, { ...asked, id }, asked.json, handed);
    } catch (error) {
      return stopped(error, largest(reading, handed.largest));
    }
  },
};

const refuse = (sentences: string[]): Outcome => ({
  stderr: sentences.map((it) => `${escaped(it)}\n`).join(""),
  exitCode: 2,
});

function answer(
  root: string,
  reading: Reading,
  asked: Asked,
  asJson: boolean,
  handed: Handed,
): Outcome {
  const { id, run } = asked;
  const may = mayReport({ reading, asked: { eval: id, run: run ?? null } });
  if ("refused" in may) return refuse([may.refused]);
  const { results } = may.ready;
  const came = reportOf(root, reading, results, asked, handed);
  if ("none" in came) return refuse(came.none);
  const { report, exit_code: exitCode } = came.reported;
  const folder = `${results}/${id}/${report.run}`;
  const text = asJson ? `${json(report)}\n` : reportText(report, folder, run !== undefined);
  return { stdout: text, exitCode };
}

/** What was asked, or the sentence that says what is wrong. */
function readReport(
  args: string[],
): { id: string | undefined; run: string | undefined; json: boolean } | string {
  const { tokens } = parseArgs({
    args,
    options: { run: { type: "string" }, json: { type: "boolean" } },
    // Then it reports everything it was given, and judges nothing.
    strict: false,
    allowPositionals: true,
    tokens: true,
  });
  const seen = new Set<string>();
  const evals: string[] = [];
  let run: string | undefined;
  const unknown = (arg: string) =>
    `sonometer report doesn't know "${arg}", only --run, --json and --help.`;
  for (const token of tokens) {
    if (token.kind === "option-terminator") return unknown("--");
    if (token.kind === "positional") {
      evals.push(token.value);
      continue;
    }
    const { name, rawName, value } = token;
    // Without a value, `cli.ts` has answered it.
    if (name === "help") return "--help takes no value.";
    if (name !== "run" && name !== "json") {
      return unknown((args[token.index] ?? rawName).replace(/=.*/s, ""));
    }
    if (seen.has(name)) return `${rawName} is given more than once.`;
    seen.add(name);
    if (name === "json") {
      if (value !== undefined) return "--json takes no value.";
      continue;
    }
    // What looks like the next option is no value, unless it stands after `=`.
    if (!value || (!token.inlineValue && value.startsWith("-"))) {
      return "--run needs the id of a run, such as --run 20261228T190200Z-kqzm.";
    }
    run = value;
  }
  if (evals.length > 1) {
    const named = evals.map((it) => `\`${it}\``).join(", ");
    return `sonometer report takes one eval at a time, and this names ${evals.length}: ${named}.`;
  }
  return { id: evals[0], run, json: seen.has("json") };
}
