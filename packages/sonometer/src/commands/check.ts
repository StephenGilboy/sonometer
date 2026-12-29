import type {
  CheckAnswer,
  EvalAnswer,
  Exception,
  Finding,
  Reading,
  State,
} from "../../types/answers.d.ts";
import { readArguments } from "../arguments.ts";
import type { Command } from "../command.ts";
import { check as ask } from "../core.ts";
import { escaped, json } from "../escape.ts";
import { readRepository } from "../reader.ts";
import { stopped } from "../stopped.ts";

export const check: Command = {
  summary: "Say what is wrong with this repository's evals, and what each could cost",
  help: `Usage: sonometer check [--json]

  --json  Print the answer as JSON

It reads .sonometer/ and the files that it names. It never opens an adapter, changes nothing, and calls no model.

Exit code 0: there is no problem.
Exit code 1: there is at least one problem.
Exit code 2: something couldn't be read, or an argument is wrong. What could be read is still checked.
Exit code 3: there is no answer.`,
  run: (args) => {
    const question = readArguments("check", args, {});
    if (typeof question === "string") return { stderr: `${question}\n`, exitCode: 2 };
    const reading = readRepository(process.cwd());
    let answer: CheckAnswer;
    try {
      answer = ask(reading);
    } catch (error) {
      return stopped(error, largest(reading));
    }
    const text = question.json ? json(answer) : written(answer);
    return { stdout: `${text}\n`, exitCode: answer.exit_code };
  },
};

/** The largest file that the core was given. */
export function largest({ files }: Reading): string | undefined {
  const sizes = Object.entries(files).flatMap(([path, file]): [string, number][] =>
    typeof file === "object" && "text" in file ? [[path, file.text.length]] : [],
  );
  return sizes.sort(([, one], [, other]) => other - one)[0]?.[0];
}

const written = (answer: CheckAnswer): string =>
  [
    section("Findings", answer.findings.map(finding)),
    ...evals(answer),
    `Requirements that no eval names: ${requirements(answer)}`,
    section("Approved exceptions in use", answer.exceptions.map(exception)),
    counts(answer.findings),
  ].join("\n\n");

const section = (heading: string, lines: string[]) =>
  lines.length === 0
    ? `${heading}: none`
    : `${heading}\n\n${lines.map((line) => `  ${line}`).join("\n")}`;

/** Every column but the last, which may hold a `|` of its own. */
export const columns = (...cells: string[]) =>
  cells.map((cell) => `${escaped(cell).replaceAll("|", "\\u{7c}")} | `).join("");

/** One line that says what was found and where. */
export function finding(it: Finding): string {
  const about = it.case === undefined ? it.eval : `${it.eval}, case ${it.case}`;
  const where = columns(it.state, about ?? "no eval", it.check, it.file, it.field ?? "no field");
  return where + escaped([it.sentence, it.needs ?? []].flat().join(" "));
}

export function exception(it: Exception): string {
  const change = it.change === "threshold" ? `${it.threshold} = ${it.value}` : it.change;
  return `${columns(it.eval, it.check, change, `approved by ${it.approved_by}`)}${escaped(it.reason)}`;
}

function evals({ evals, files_hiding_evals: hiding }: CheckAnswer): string[] {
  const shown = evals.flatMap((it) => [
    escaped(it.id),
    `  Status: ${it.status}`,
    `  Estimated cost: ${cost(it)}`,
  ]);
  const isMissing = (it: EvalAnswer) => it.estimated_cost === "not recorded";
  return [
    ...(evals.length === 0 ? [] : [section("Evals", shown)]),
    ...(evals.every(isMissing)
      ? []
      : [
          "An estimated cost is the most that a run could cost if the numbers of tokens in the definition are right and no reply has to be asked for twice. It leaves out model roles that the eval doesn't need.",
        ]),
    ...(evals.some(isMissing)
      ? [
          "A cost is not recorded when no price for a model could be read from `.sonometer/sonometer.toml`, when the cases or the validation set can't be read, when nothing says what scores an assertion, when a field it needs has a problem, which may be one of a control, or when it is too large to work out.",
        ]
      : []),
    ...(hiding.length === 0
      ? []
      : [
          `There may be evals that are not shown. The problems above say why, in: ${paths(hiding)}.`,
        ]),
    ...(evals.length === 0 && hiding.length === 0 ? ["There are no evals."] : []),
  ];
}

const cost = ({ estimated_cost }: EvalAnswer): string =>
  estimated_cost === "not recorded"
    ? estimated_cost
    : `${dollars(estimated_cost)}, the most this eval could cost`;

const DOLLARS = new Intl.NumberFormat("en-US", {
  style: "currency",
  currency: "USD",
  minimumFractionDigits: 2,
  // As many as there can be, so that no small cost looks like none.
  maximumFractionDigits: 100,
});

/** Without what binary numbers add, as in 0.30000000000000004. */
export const dollars = (amount: number): string => DOLLARS.format(Number(amount.toPrecision(12)));

function requirements(answer: CheckAnswer): string {
  const ids = answer.requirements_not_tested;
  if (ids === null) {
    return `not known. The problems above say why, in: ${paths(answer.files_hiding_requirements)}.`;
  }
  return ids.length === 0 ? "none" : ids.map(escaped).join(", ");
}

const paths = (files: string[]) => files.map((file) => `\`${escaped(file)}\``).join(", ");

function counts(findings: Finding[]): string {
  const count = (state: State) => findings.filter((it) => it.state === state).length;
  const problems = count("problem");
  return `${problems} ${problems === 1 ? "problem" : "problems"}, ${count("careful")} careful, ${count("fine")} fine, ${count("not known")} not known`;
}
