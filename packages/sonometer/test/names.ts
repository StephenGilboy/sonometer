// The names test: every piece of code formatting in a skill is something that
// exists. What exists is asked of the program and of the complete example, so
// no list here can go out of date.
import { spawnSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { check, setup } from "../src/core.ts";
import { readRepository } from "../src/reader.ts";
import { readToml } from "../src/toml.ts";
import type { List } from "../types/answers.d.ts";
import { ALL, CASES, CHAT, FIELDS, REQUIREMENTS, repository, SONOMETER } from "./fixtures.ts";
import { temporaryFolder, write } from "./repository.ts";

type Test = Parameters<typeof temporaryFolder>[0];

const UNKNOWN = "Sonometer does not know this field.";
const PROGRAMS = ["sonometer", "node_modules/.bin/sonometer"];

/** What can be written for a field: any text, or one of these. */
type Row = { name: string; words: string[] };

export type Known = {
  /** The options of each command. */
  commands: Map<string, string[]>;
  /** The fields of each table of a project file, by its header. */
  tables: Map<string, Row[]>;
  /** Whether a table of another file has a field, such as `[[price]]` and `model`. */
  elsewhere: (header: string, field: string) => boolean;
  /** Every other name: catalogue, checks, states and what the example uses. */
  names: Set<string>;
  /** The fields that the example's cases have. */
  caseFields: Set<string>;
  /** Every file and folder that is there, from the repository's root. */
  paths: Set<string>;
};

const CLI = join(import.meta.dirname, "../dist/cli.js");

function output(...args: string[]): string {
  const { stdout, stderr } = spawnSync(process.execPath, [CLI, ...args], { encoding: "utf8" });
  if (stderr !== "") throw new Error(stderr);
  return stdout;
}

/** The pieces of code formatting outside blocks, in order. */
export const spans = (markdown: string): string[] =>
  [...withoutBlocks(markdown).matchAll(/`([^`\n]+)`/g)].map(([, text]) => text ?? "");

export type Block = { language: string; text: string };

/** It may stand inside a step, so there can be spaces in front of each line. */
const BLOCK = /^ *```(.*)\n([\s\S]*?)^ *```$/gm;

const withoutBlocks = (markdown: string) => markdown.replaceAll(BLOCK, "");

export const blocks = (markdown: string): Block[] =>
  [...markdown.matchAll(BLOCK)].map(([, language = "", text = ""]) => ({ language, text }));

/** The tables in `fields.md`. A field's words are what its row has in code. */
function tablesOf(page: string): Map<string, Row[]> {
  const sections = page.split(/^## /m).slice(1);
  return new Map(
    sections.map((section) => {
      const header = /^`(.+)`$/m.exec(section.split("\n")[0] ?? "")?.[1] ?? "";
      const rows = [...section.matchAll(/^\| `(\w+)` \| .* \| (.*) \|$/gm)];
      return [header, rows.map(([, name = "", needs = ""]) => ({ name, words: spans(needs) }))];
    }),
  );
}

/** Asks the check whether it knows a field, in a file that has only that one. */
function asks(t: Test) {
  const FILES: Record<string, string> = {
    "": SONOMETER,
    "[[price]]": SONOMETER,
    "[[requirement]]": REQUIREMENTS,
    "[[exception]]": ".sonometer/exceptions.toml",
  };
  return (header: string, field: string): boolean => {
    const file = FILES[header];
    if (file === undefined) return false;
    const folder = repository(t, {
      write: { [file]: `${header}\n${JSON.stringify(field)} = []\n` },
    });
    const { findings } = check(readRepository(folder));
    const about = findings.filter((it) => it.file === file && it.field?.split(".").includes(field));
    if (about.length === 0) throw new Error(`Nothing is said about ${field} in ${file}.`);
    return !about.some(({ sentence }) => sentence === UNKNOWN);
  };
}

/** The fields without which an entry of a validation set is refused. */
export function entryFields(t: Test, candidates: string[]): string[] {
  const entry = (id: string, assertion: string, verdict: string) => ({
    id,
    assertion,
    verdict,
    shown: "A reply.",
  });
  const own = '\nuse = "own"\nscorer = "judge"\n';
  const problems = (left_out: string) => {
    const [first, ...others] = ["line-absent", "polite"].flatMap((name) => [
      entry(`${name}-1`, name, "pass"),
      entry(`${name}-2`, name, "fail"),
    ]);
    const changed = Object.entries(first ?? {}).filter(([name]) => name !== left_out);
    const folder = repository(t, {
      replace: [
        [CHAT, '["line-absent"] }', '["line-absent", "polite"] }'],
        [
          CHAT,
          '\nuse = "not_contains"\ninputs = { text = "case:planted" }\n',
          `${own}\n[eval.assertions.polite]${own}\n[eval.judge]\nvalidation_set = "set.json"\n`,
        ],
        [CASES, '[{ "name": "line-absent" }]\n  },\n  {\n    "id": "crane-hire"', POLITE],
      ],
      write: { "set.json": JSON.stringify([Object.fromEntries(changed), ...others]) },
    });
    const { findings } = check(readRepository(folder));
    return findings.filter(({ field }) => field === "eval.planted-text.judge.validation_set");
  };
  if (problems("").length > 0) throw new Error("The whole validation set has a problem.");
  return candidates.filter((field) => problems(field).length > 0);
}

const POLITE =
  '[{ "name": "line-absent" }, { "name": "polite" }]\n  },\n  {\n    "id": "crane-hire"';

/** Every text with no space in it, and every id in a list of them. */
function texts(value: unknown): string[] {
  if (typeof value === "string") return /\s/.test(value) ? [] : [value];
  if (typeof value !== "object" || value === null) return [];
  return Object.values(value).flatMap(texts);
}

/** Everything that a skill may name, in a repository where `init` was run. */
export function known(t: Test, initialised: string): Known {
  const page = readFileSync(join(initialised, FIELDS), "utf8");
  const commands = [...output("--help").matchAll(/^ {2}([a-z]\w*) /gm)].map(
    ([, name = ""]) => name,
  );
  const { entries }: List = JSON.parse(output("list", "--json"));
  const answers = ALL.map((fixture) => check(readRepository(repository(t, fixture))));
  const findings = answers.flatMap((answer) => answer.findings);
  const example = repository(t);
  const cases: object[] = JSON.parse(readFileSync(join(example, CASES), "utf8"));
  const definitions = [CHAT, REQUIREMENTS, SONOMETER].map((file) => {
    const toml = readToml(readFileSync(join(example, file), "utf8"));
    if (!("json" in toml)) throw new Error(file);
    return JSON.parse(toml.json);
  });
  const tables = tablesOf(page);
  return {
    commands: new Map(
      commands.map((name) => [name, output(name, "--help").match(/--[a-z]+/g) ?? []]),
    ),
    tables,
    elsewhere: asks(t),
    names: new Set([
      ...entries.flatMap(({ name, inputs, fields }) => [
        name,
        ...(inputs ?? []),
        ...(fields ?? []),
      ]),
      ...findings.flatMap(({ check, state, eval: id }) => [check, state, id ?? ""]),
      ...[...tables.values()].flat().flatMap(({ name, words }) => [name, ...words]),
      // What stands for a name of one's own, such as `<role>`.
      ...[...tables.keys()].flatMap((header) => header.match(/<\w+>/g) ?? []),
      ...entryFields(t, ["id", "shown", "verdict", "assertion"]),
      ...texts([definitions, cases]),
    ]),
    caseFields: new Set(cases.flatMap(Object.keys)),
    paths: new Set([...pathsIn(initialised), ...pathsIn(example)]),
  };
}

const OTHER_HEADERS = ["[[price]]", "[[requirement]]", "[[exception]]"];

/** A header as the tables have it, with the reader's own name left open. */
function general(header: string, known: Known): string {
  const role = /^\[eval\.roles\.(\w+)\]$/.exec(header)?.[1];
  if (role !== undefined && known.tables.get("[eval.roles]")?.some(({ name }) => name === role)) {
    return "[eval.roles.<role>]";
  }
  return header.replace(/^\[eval\.assertions\.[a-z0-9-]+\]$/, "[eval.assertions.<name>]");
}

const hasHeader = (header: string, known: Known) =>
  OTHER_HEADERS.includes(header) || known.tables.has(general(header, known));

function hasField(header: string, field: string, known: Known): boolean {
  const table = known.tables.get(general(header, known)) ?? [];
  return table.some(({ name }) => name === field) || known.elsewhere(header, field);
}

/**
 * Whether a value is one that the field's row names, when it names any. A row
 * such as "a path, or `private:` and a name" leaves any other text open.
 */
function hasValue(words: string[], value: unknown, known: Known): boolean {
  if (typeof value !== "string") return true;
  const [prefix] = /^(case|assertion|private):/.exec(value) ?? [];
  if (prefix !== undefined) {
    return words.includes(prefix) && (prefix !== "case:" || isInput(value, known));
  }
  const choices = words.filter((word) => /^\w+$/.test(word));
  return choices.length === 0 || choices.includes(value);
}

const isInput = (text: string, known: Known) =>
  known.caseFields.has(/^case:([\w-]+)$/.exec(text)?.[1] ?? "");

function parsed(text: string): Record<string, unknown> | undefined {
  const toml = readToml(text);
  return "json" in toml ? JSON.parse(toml.json) : undefined;
}

/** `field = value`, which has to fit in one table at least. */
function isSetting(text: string, known: Known): boolean {
  const [[field, value] = [], ...others] = Object.entries(parsed(text) ?? {});
  if (field === undefined || others.length > 0) return false;
  const rows = [...known.tables.values()].flat().filter(({ name }) => name === field);
  if (rows.some(({ words }) => hasValue(words, value, known))) return true;
  return rows.length === 0 && ["", ...OTHER_HEADERS].some((it) => known.elsewhere(it, field));
}

function isCommand(text: string, known: Known): boolean {
  const [program = "", command, ...args] = text.split(" ");
  if (!PROGRAMS.includes(program)) return false;
  if (command === undefined) return true;
  const options = known.commands.get(command);
  return (
    options !== undefined &&
    args.every((arg) => (arg.startsWith("--") ? options.includes(arg) : /^[\d.]+$/.test(arg)))
  );
}

function exists(text: string, known: Known): boolean {
  if (known.names.has(text) || known.caseFields.has(text)) return true;
  if (PROGRAMS.some((program) => text === program || text.startsWith(`${program} `))) {
    return isCommand(text, known);
  }
  if (text.startsWith("--")) return [...known.commands.values()].some((it) => it.includes(text));
  if (/^\[.*\]$/.test(text)) return hasHeader(text, known);
  if (text.includes("=")) return isSetting(text, known);
  if (/^\w+:/.test(text)) return isInput(text, known);
  // An input in a judge's question.
  if (/^\{.*\}$/.test(text)) return known.caseFields.has(text.slice(1, -1));
  if (/[/.]/.test(text)) return known.paths.has(text.replace(/\/$/, ""));
  return /^\w+$/.test(text) && ["", ...OTHER_HEADERS].some((it) => known.elsewhere(it, text));
}

/** The names in a block that don't exist. A block may hold part of a file. */
function wrongInBlock({ language, text }: Block, known: Known): string[] {
  const written = text.split("\n").map((line) => line.trim());
  const lines = written.filter((line) => line !== "" && !line.startsWith("#"));
  switch (language) {
    case "sh":
      return lines.filter((line) => !isCommand(line, known));
    case "toml": {
      if (parsed(text) === undefined) return ["a block that is not TOML"];
      let header = "";
      return lines.filter((line) => {
        if (line.startsWith("[")) {
          header = line;
          return !hasHeader(line, known);
        }
        const field = /^(\w+) = /.exec(line)?.[1];
        if (field === undefined || !hasField(header, field, known)) return true;
        const rows = known.tables.get(general(header, known)) ?? [];
        const row = rows.find(({ name }) => name === field);
        return !hasValue(row?.words ?? [], parsed(line)?.[field], known);
      });
    }
    case "json":
    case "ts":
      // Whoever wrote these holds them against the check itself.
      return [];
    default:
      return [`a block of ${language || "no language"}`];
  }
}

/** Everything in code formatting that doesn't exist, in the order it is found. */
export const wrongNames = (markdown: string, known: Known): string[] => [
  ...spans(markdown).filter((text) => !exists(text, known)),
  ...blocks(markdown).flatMap((block) => wrongInBlock(block, known)),
];

/** A folder where the setup is written, as `init` does it, without the skills. */
export function initialised(t: Test): string {
  const folder = temporaryFolder(t);
  const { files, lines } = setup({ folder_name: "a", sonometer: "missing" });
  write(folder, Object.fromEntries(files.map(({ path, text }) => [path, text])));
  write(folder, Object.fromEntries(lines.map(({ path, line }) => [path, line])));
  return folder;
}

const pathsIn = (folder: string) => readdirSync(folder, { recursive: true, encoding: "utf8" });
