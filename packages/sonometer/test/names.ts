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

/** What comes after an option in its command's help, such as `<n>`. */
type Option = string | undefined;

/** What a command takes. `names` says whether an eval's id comes first. */
type Taken = { names: boolean; options: Map<string, Option>; usages: Usage[] };

/** The options in one line of a command's usage, and those that it can't do without. */
type Usage = { all: string[]; needed: string[] };

export type Known = {
  commands: Map<string, Taken>;
  /** What may stand for `<name>` after `--script`. */
  scripts: Set<string>;
  /** The full id of each eval in the example. */
  evals: Set<string>;
  /** The fields of each table of a project file, by its header. */
  tables: Map<string, Row[]>;
  /** Whether a table of another file has a field, such as `[[price]]` and `model`. */
  elsewhere: (header: string, field: string) => boolean;
  /** The inputs that each assertion of the catalogue takes. */
  inputs: Map<string, string[]>;
  /** The fields that hold a number in the example. */
  numbers: Set<string>;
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

const SPAN = /`([^`\n]+)`/g;

/** The pieces of code formatting outside blocks, in order. */
export const spans = (markdown: string): string[] =>
  [...withoutBlocks(markdown).matchAll(SPAN)].map(([, text]) => text ?? "");

export type Block = { language: string; text: string };

/** It may stand inside a step, so there can be spaces in front of each line. */
const BLOCK = /^ *```(.*)\n([\s\S]*?)^ *```$/gm;

const withoutBlocks = (markdown: string) => markdown.replaceAll(BLOCK, "");

export const blocks = (markdown: string): Block[] =>
  [...markdown.matchAll(BLOCK)].map(([, language = "", text = ""]) => ({ language, text }));

/**
 * Whether there is code formatting that `spans` and `blocks` don't see. They
 * read the plainest form of each, and a skill has to keep to that.
 */
function hasUnread(markdown: string): boolean {
  // A fence inside a block means that an earlier one was never closed.
  if (blocks(markdown).some(({ text }) => text.includes("```"))) return true;
  const rest = withoutBlocks(markdown).replaceAll(SPAN, "");
  return /[`\r]|~~~|<(code|pre)\b/i.test(rest) || hasIndentedCode(rest);
}

/** A list marker or a quote, with code indented after it on the same line. */
const INDENTED_AFTER = /^ *(?:(?:[-*+>]|\d+[.)]) *)*(?:[-*+>]|\d+[.)])(?: {5}| *\t)/;

/** Whether a line starts four columns after the text that it belongs to. */
function hasIndentedCode(markdown: string): boolean {
  let start = 0;
  for (const line of markdown.split("\n")) {
    const [indent = ""] = /^\s*/.exec(line) ?? [];
    if (indent === line) continue;
    if (INDENTED_AFTER.test(line)) return true;
    if (indent.includes("\t") || indent.length >= start + 4) return true;
    // The text of a list's step starts after its marker.
    const [marker] = /^ *([-*+]|\d+[.)]) +/.exec(line) ?? [];
    start = marker?.length ?? Math.min(start, indent.length);
  }
  return false;
}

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
    // An empty list is wrong for every field but `price` and its like. Those
    // have a header to be named by.
    return about.length > 0 && !about.some(({ sentence }) => sentence === UNKNOWN);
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

/** How an input may start, such as `case:`, in what the check says of a wrong one. */
export function inputStarts(t: Test): string[] {
  const inputs = '\nuse = "cost"\ninputs = { reference = "nowhere" }\n';
  const folder = repository(t, {
    replace: [[CHAT, '\nuse = "not_contains"\ninputs = { text = "case:planted" }\n', inputs]],
  });
  const { findings } = check(readRepository(folder));
  const about = findings.filter(({ field }) => field?.endsWith(".inputs.reference"));
  return about.flatMap(({ needs }) => spans(needs ?? "").filter((it) => it.endsWith(":")));
}

const POLITE =
  '[{ "name": "line-absent" }, { "name": "polite" }]\n  },\n  {\n    "id": "crane-hire"';

/** Every text with no space in it, and every id in a list of them. */
function texts(value: unknown): string[] {
  if (typeof value === "string") return /\s/.test(value) ? [] : [value];
  if (typeof value !== "object" || value === null) return [];
  return Object.values(value).flatMap(texts);
}

/** The name of every field that holds a number, at any depth. */
function numbersIn(value: unknown): string[] {
  if (typeof value !== "object" || value === null) return [];
  return Object.entries(value).flatMap(([name, it]) =>
    typeof it === "number" ? [name] : numbersIn(it),
  );
}

/** What a command's help says that it takes. `--help` goes with each command. */
function takenBy(name: string): Taken {
  const help = output(name, "--help");
  const options = new Map<string, Option>([["--help", undefined]]);
  for (const [, option = "", value] of help.matchAll(/(--[a-z]+)(?: (<\w+>(?:=<\w+>)?))?/g)) {
    options.set(option, options.get(option) ?? value);
  }
  const lines = help.matchAll(new RegExp(`^(?:Usage:| {6}) sonometer ${name}\\b(.*)$`, "gm"));
  const optionsIn = (text: string) => text.match(/--[a-z]+/g) ?? [];
  const usages = [...lines].map(([, line = ""]) => ({
    all: optionsIn(line),
    needed: optionsIn(line.replaceAll(/\[.*?\]/g, "")),
  }));
  return { names: help.includes(`Usage: sonometer ${name} <eval>`), options, usages };
}

/**
 * The names in the contract of an adapter: its types, their fields and the values
 * of those, and what its comments have in code formatting.
 */
function contract(): string[] {
  const text = readFileSync(join(import.meta.dirname, "../types/adapter.d.ts"), "utf8");
  const COMMENT = /\/\*[\s\S]*?\*\//g;
  const comments = (text.match(COMMENT) ?? []).map((it) => it.replaceAll(/\n *\* ?/g, " "));
  const code = text.replaceAll(COMMENT, "");
  const found = [/\btype (\w+)/g, /\b"?(\w+)"?\??: /g, /[:=] "(\w+)"/g];
  const names = found.flatMap((it) => [...code.matchAll(it)].map(([, name = ""]) => name));
  return [...names, ...comments.flatMap(spans)];
}

/** Where the contract is once the package is installed. */
function contractPath(): string {
  const file = readFileSync(join(import.meta.dirname, "../package.json"), "utf8");
  const { name, exports } = JSON.parse(file);
  return join("node_modules", name, exports["."].types);
}

/** The files that a run writes in its folder, and the fields of their records. */
function writtenByRun(t: Test, id: string): string[] {
  const root = repository(t);
  const { status } = spawnSync(process.execPath, [CLI, "run", id, "--dry"], { cwd: root });
  if (status !== 0) throw new Error(`The dry run of ${id} ended with exit code ${status}.`);
  const folder = join(root, ".sonometer/results", id);
  const [run = ""] = readdirSync(folder);
  const files = readdirSync(join(folder, run));
  const text = readFileSync(join(folder, run, "run.jsonl"), "utf8");
  const call = text.split("\n").find((line) => line.startsWith('{"call":')) ?? "{}";
  return [...files, ...Object.keys(JSON.parse(call).call)];
}

/** What a live run says that it needs, when nobody could say yes to it. */
function neededLive(t: Test, id: string): string[] {
  // An environment of its own, so that no sign-in of whoever runs this is near.
  const env = { PATH: process.env.PATH, CI: "true" };
  const { status, stderr } = spawnSync(process.execPath, [CLI, "run", id, "--live"], {
    ...{ cwd: repository(t), encoding: "utf8", env, stdio: "pipe" },
  });
  if (status !== 2) throw new Error(stderr);
  return spans(stderr);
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
  const [id = ""] = check(readRepository(example)).evals.map((it) => it.id);
  const scripts = output("run", "--help").split("The scripts:")[1]?.split("\n\n")[1] ?? "";
  return {
    commands: new Map(commands.map((name) => [name, takenBy(name)])),
    scripts: new Set([...scripts.matchAll(/^ {2}(\S+) /gm)].map(([, name = ""]) => name)),
    evals: new Set([id]),
    tables,
    elsewhere: asks(t),
    inputs: new Map(entries.flatMap(({ name, inputs }) => (inputs ? [[name, inputs]] : []))),
    numbers: new Set(numbersIn(definitions)),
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
      ...inputStarts(t),
      ...texts([definitions, cases]),
      ...contract(),
      ...writtenByRun(t, id),
      ...neededLive(t, id),
    ]),
    caseFields: new Set(cases.flatMap(Object.keys)),
    paths: new Set([...pathsIn(initialised), ...pathsIn(example), contractPath()]),
  };
}

const OTHER_HEADERS = ["[[price]]", "[[requirement]]", "[[exception]]"];

/** The tables whose names are the reader's own, so the page has no rows for them. */
const OPEN_HEADERS = ["[eval.assertions]", "[eval.assertions.<name>.inputs]", "[eval.parameters]"];

/** A header as the tables have it, with the reader's own name left open. */
function general(header: string, known: Known): string {
  const role = /^\[eval\.roles\.(\w+)\]$/.exec(header)?.[1];
  if (role !== undefined && known.tables.get("[eval.roles]")?.some(({ name }) => name === role)) {
    return "[eval.roles.<role>]";
  }
  return header.replace(
    /^\[eval\.assertions\.[a-z0-9-]+(\.inputs)?\]$/,
    "[eval.assertions.<name>$1]",
  );
}

const hasHeader = (header: string, known: Known) =>
  [...OTHER_HEADERS, ...OPEN_HEADERS].includes(general(header, known)) ||
  known.tables.has(general(header, known));

/** The header of the table at a path, such as `eval.control`, when there is one. */
const headerAt = (path: string, known: Known): string | undefined =>
  [`[${path}]`, `[[${path}]]`].find((header) => hasHeader(header, known));

type Table = Record<string, unknown>;

const isTable = (value: unknown): value is Table =>
  typeof value === "object" && value !== null && !Array.isArray(value);

/** The words that a value has to be one of, when its row names any. */
const choices = (words: string[]) => words.filter((word) => /^\w+$/.test(word));

/**
 * Whether a value is one that the field's row names, when it names any. A row
 * such as "a path, or `private:` and a name" leaves any other text open.
 */
function hasValue(field: string, words: string[], value: unknown, known: Known): boolean {
  if (known.numbers.has(field)) return typeof value === "number";
  // A field that takes a table has one on the page, and is held to that.
  if ([value].flat(Infinity).some(isTable)) return false;
  if (typeof value !== "string") return choices(words).length === 0;
  const [prefix] = /^(case|assertion|private):/.exec(value) ?? [];
  if (prefix !== undefined) {
    return words.includes(prefix) && (prefix !== "case:" || isInput(value, known));
  }
  return choices(words).length === 0 || choices(words).includes(value);
}

const isInput = (text: string, known: Known) =>
  known.caseFields.has(/^case:([\w-]+)$/.exec(text)?.[1] ?? "");

function parsed(text: string): Table | undefined {
  const toml = readToml(text);
  return "json" in toml ? JSON.parse(toml.json) : undefined;
}

/** The inputs that an assertion takes, or nothing when anybody may choose them. */
function inputsOf({ use, question }: Table, known: Known): string[] | undefined {
  if (use === "model_graded") {
    return [...String(question).matchAll(/\{([^{}]+)\}/g)].map(([, name = ""]) => name);
  }
  return known.inputs.get(String(use));
}

/** The fields in a table that don't exist, or whose value doesn't fit, at any depth. */
function wrongFields(path: string, table: Table, known: Known): string[] {
  const header = path === "" ? "" : (headerAt(path, known) ?? "");
  const rows = known.tables.get(general(header, known)) ?? [];
  return Object.entries(table).flatMap(([field, value]) => {
    const wrong = [`${field} = ${JSON.stringify(value)}`];
    const row = rows.find(({ name }) => name === field);
    if (path === "eval.parameters") return typeof value === "string" ? [] : wrong;
    const below = path === "" ? field : `${path}.${field}`;
    const headerBelow = headerAt(below, known);
    if (row === undefined && headerBelow === undefined && !known.elsewhere(header, field)) {
      return wrong;
    }
    if (field === "inputs") {
      const names = inputsOf(table, known);
      const fits = ([name, from]: [string, unknown]) =>
        typeof from === "string" &&
        /^(case|assertion):/.test(from) &&
        hasValue(name, row?.words ?? [], from, known) &&
        (names === undefined || names.includes(name));
      return isTable(value) && Object.entries(value).every(fits) ? [] : wrong;
    }
    if (headerBelow === undefined) {
      return hasValue(field, row?.words ?? [], value, known) ? [] : wrong;
    }
    // Above a table such as `[eval.judge]`, the eval may be left unsaid.
    const isList = headerBelow.startsWith("[[") && !(below === "eval" && isTable(value));
    const tables = isList ? value : [value];
    if (!Array.isArray(tables) || !tables.every(isTable)) return wrong;
    return tables.flatMap((it) => wrongFields(below, it, known));
  });
}

const pathOf = (header: string) => header.replace(/^\[+|\]+$/g, "");

/**
 * `field = value`, which has to fit in one table at least. When a table names
 * the values of that field, only those count: a skill that means another table
 * can show a block with its header.
 */
function isSetting(text: string, known: Known): boolean {
  const table = parsed(text) ?? {};
  // It is one line, so it can't hold two fields.
  const [field] = Object.keys(table);
  if (field === undefined) return false;
  const places = [...known.tables].flatMap(([header, rows]) => {
    const row = rows.find(({ name }) => name === field);
    if (row === undefined) return [];
    const path = pathOf(header);
    const isPlain = headerAt(path === "" ? field : `${path}.${field}`, known) === undefined;
    return [{ path, names: isPlain && choices(row.words).length > 0 }];
  });
  const naming = places.filter(({ names }) => names);
  const paths = (naming.length > 0 ? naming : places).map(({ path }) => path);
  const elsewhere = ["", ...OTHER_HEADERS.map(pathOf)];
  return (paths.length > 0 ? paths : elsewhere).some(
    (path) => wrongFields(path, table, known).length === 0,
  );
}

/** Whether something can stand for what the help calls `<name>`. */
function fits(value: string, placeholder: string, option: string, known: Known): boolean {
  switch (`${option} ${placeholder}`) {
    case "--script <name>":
      return known.scripts.has(value);
    case "--model <role>=<model>": {
      const [role, model, ...more] = value.split("=");
      const roles = known.tables.get("[eval.roles]") ?? [];
      return roles.some(({ name }) => name === role) && !!model && more.length === 0;
    }
    case "--run <id>":
      return value === placeholder;
    default:
      return placeholder === "<n>" && /^\d+(\.\d+)?$/.test(value);
  }
}

function isCommand(text: string, known: Known): boolean {
  const [program = "", command, ...args] = text.split(" ");
  if (!PROGRAMS.includes(program)) return false;
  if (command === undefined || (command === "--help" && args.length === 0)) return true;
  const taken = known.commands.get(command);
  if (taken === undefined) return false;
  // Alone, or with `--help`, it only names the command.
  if (taken.names && args.length > 0 && args[0] !== "--help") {
    if (!known.evals.has(args.shift() ?? "")) return false;
    return goTogether(args, taken) && areOptions(args, taken, known);
  }
  return args.length === 0 || (goTogether(args, taken) && areOptions(args, taken, known));
}

/**
 * Whether one line of the usage has them all, each once, and lacks none that it
 * needs. Options that stand without their command may lack some.
 */
function goTogether(args: string[], { options, usages }: Taken, isAlone = false): boolean {
  const given = args.filter((it) => it.startsWith("--"));
  if (given.includes("--help")) return given.length === 1;
  // Only a role's model may be there more than once, and each role once.
  const once = args.flatMap((it, index) => {
    if (!it.startsWith("--")) return [];
    const isOfRole = options.get(it) === "<role>=<model>";
    return [isOfRole ? `${it} ${args[index + 1]?.split("=")[0]}` : it];
  });
  if (new Set(once).size < once.length) return false;
  return usages.some(
    ({ all, needed }) =>
      given.every((it) => all.includes(it)) &&
      (isAlone || needed.every((it) => given.includes(it))),
  );
}

/** Whether these are options of a command, each with the value that it needs. */
function areOptions(args: string[], { options }: Pick<Taken, "options">, known: Known): boolean {
  const [option, ...others] = args;
  if (option === undefined) return true;
  if (!options.has(option)) return false;
  const placeholder = options.get(option);
  if (placeholder === undefined) return areOptions(others, { options }, known);
  const [value = "", ...after] = others;
  return fits(value, placeholder, option, known) && areOptions(after, { options }, known);
}

function exists(text: string, known: Known): boolean {
  if ([known.names, known.caseFields, known.scripts].some((it) => it.has(text))) return true;
  if (PROGRAMS.some((program) => text === program || text.startsWith(`${program} `))) {
    return isCommand(text, known);
  }
  if (text.startsWith("--")) {
    // An option may stand alone, or with its value.
    const commands = [...known.commands.values()];
    const args = text.split(" ");
    const fit = (it: Taken) => goTogether(args, it, true) && areOptions(args, it, known);
    return commands.some((it) => it.options.has(text) || fit(it));
  }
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
      const table = parsed(text);
      if (table === undefined) return ["a block that is not TOML"];
      const headers = lines.flatMap(
        (line) => /^\[+[a-zA-Z][\w.-]*\]+(?=\s*(?:#|$))/.exec(line) ?? [],
      );
      return [
        ...headers.filter((header) => !hasHeader(header, known)),
        ...wrongFields("", table, known),
      ];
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
  ...(hasUnread(markdown) ? ["code formatting that was not read"] : []),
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
