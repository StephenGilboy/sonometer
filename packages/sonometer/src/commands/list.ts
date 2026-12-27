import type { Entry, EntryKind } from "../../types/answers.d.ts";
import { readArguments } from "../arguments.ts";
import type { Command } from "../command.ts";
import { list as ask } from "../core.ts";
import { escaped, json } from "../escape.ts";
import { readProjects } from "../reader.ts";

const HEADINGS: Record<EntryKind, string> = {
  assertion: "Assertions",
  scorer: "Scorers",
  role: "Model roles",
  metric: "Metrics",
  stopping_rule: "Stopping rules",
  control: "Controls",
  score: "Scores",
};

export const list: Command = {
  summary: "Show what an eval can use, and what this repository adds",
  help: `Usage: sonometer list [--json]

  --json  Print the answer as JSON

It leaves out an own assertion that has a fault, and \`sonometer check\` says what is wrong with it.

Exit code 0: every file it needs could be read.
Exit code 2: a file or folder couldn't be read, or an argument is wrong. What could be read is shown.
Exit code 3: there is no answer.`,
  run: (args) => {
    const question = readArguments("list", args, {});
    if (typeof question === "string") return { stderr: `${question}\n`, exitCode: 2 };
    const answer = ask(readProjects(process.cwd()));
    const text = question.json ? json(answer.list) : written(answer.list.entries);
    return {
      stdout: `${text}\n`,
      stderr: answer.unread.map((sentence) => `${escaped(sentence)}\n`).join(""),
      exitCode: answer.unread.length === 0 ? 0 : 2,
    };
  },
};

function written(entries: Entry[]): string {
  const groups = Map.groupBy(entries, ({ kind }) => kind);
  return [...groups]
    .map(([kind, group]) => `${HEADINGS[kind]}\n\n${group.flatMap(lines).join("\n")}`)
    .join("\n\n");
}

/** What is null doesn't apply to the entry, and has no line. */
function lines({ name, own, ...entry }: Entry): string[] {
  const details = {
    Scorer: entry.scorer,
    Inputs: entry.inputs && listed(entry.inputs),
    "Other fields": entry.fields && listed(entry.fields),
    "Passes when": entry.passes_when,
  };
  return [
    `  ${escaped(name)}${own ? " (this repository's own)" : ""}`,
    ...Object.entries(details).flatMap(([label, text]) =>
      text === null ? [] : [`    ${label}: ${text}`],
    ),
  ];
}

const listed = (names: string[]) => (names.length === 0 ? "none" : names.join(", "));
