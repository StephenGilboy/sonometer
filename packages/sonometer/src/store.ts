// Keeps the records of a run on the disk. Nothing that is there is changed or
// removed, and every line is on the disk before the run goes on.
import {
  closeSync,
  type Dirent,
  existsSync,
  fsyncSync,
  mkdirSync,
  openSync,
  readdirSync,
  readFileSync,
  renameSync,
  rmdirSync,
} from "node:fs";
import { dirname, join, relative, sep } from "node:path";
import type { Definitions, Folder } from "../types/answers.d.ts";
import { git } from "./commit.ts";
import { hides, keptInGit } from "./core.ts";
import { find } from "./places.ts";
import {
  type Failure,
  fill,
  folderAt,
  isLink,
  isThere,
  look as lookAt,
  makeFolder,
  notWritten,
  quoted,
  write,
} from "./writer.ts";

const RECORDS = "run.jsonl";
const REPORT = "report.json";

/** Where a run is written to. Both are paths from the repository's root. */
export type Where = { results: string; eval: string };

const names = (path: string) => path.split(/[\\/]/);

const ignored = (results: string) => ({ path: `${results}/.gitignore`, text: "*\n" });

/**
 * What is in the way of a run's folder, without writing anything. `root` is the
 * real path of the repository.
 */
export function look(
  root: string,
  { results, eval: id }: Where,
  definitions: Folder<Definitions>,
): Failure | undefined {
  const folder = folderAt(root, [...names(results), ...names(id)]);
  if (typeof folder === "object" && "failed" in folder) return folder;
  // A link may lead to what a definition's own path would not.
  const { paths, unread } = keptInGit(definitions);
  const kept = paths.flatMap((named) => {
    const is_at = placeOf(root, named);
    return is_at === undefined ? [] : [{ named, is_at }];
  });
  const hidden = hides({ results, is_at: placeOf(root, results) ?? results, kept, unread });
  if (hidden !== null) return { failed: hidden };
  const step = ignored(results);
  if (isLink(join(root, step.path))) {
    return {
      failed: `${quoted(step.path)} is a link, and git doesn't read a link of that name. Remove it, and the run writes a file there that keeps the results out of git.`,
    };
  }
  const found = lookAt(root, step);
  if (typeof found === "object") return "failed" in found ? found : undefined;
  // Nobody wrote another `.gitignore`, so git leaves out all that is in there.
  const place = find(root, names(results));
  if (place === "missing" || "blocked" in place) return undefined;
  const other = notOfARun(place.at);
  if (other === undefined) return undefined;
  const path = [...names(results), ...other].join("/");
  return {
    failed: `A run can't write to the results folder ${quoted(results)}, because git leaves out everything in it, and ${quoted(path)} isn't from a run. Move that out of the folder, or write another folder as \`results\` in \`.sonometer/sonometer.toml\`.`,
  };
}

/** What a system puts into any folder that a person opens. */
const OF_THE_SYSTEM = [".DS_Store", "Thumbs.db", "desktop.ini"];

/**
 * The names on the way to the first thing in a results folder that no run made,
 * whoever knows of it. Runs are in `<project>/<eval>/<run>`, and what else is in
 * the folder of a run is not looked at. A folder with nothing in it hides
 * nothing.
 */
function notOfARun(at: string, above: string[] = []): string[] | undefined {
  let all: Dirent[];
  try {
    all = readdirSync(at, { withFileTypes: true });
  } catch {
    return above;
  }
  if (above.length === 3 && all.some((it) => it.name === RECORDS)) return undefined;
  for (const it of all) {
    if (OF_THE_SYSTEM.includes(it.name)) continue;
    if (above.length === 0 && it.name === ".gitignore") continue;
    const path = [...above, it.name];
    const other = it.isDirectory() ? notOfARun(join(at, it.name), path) : path;
    if (other !== undefined) return other;
  }
  return undefined;
}

/**
 * The path from the root on which something really is. What isn't there yet
 * would be made below the last folder that is.
 */
function placeOf(root: string, path: string): string | undefined {
  const all = names(path);
  for (let there = all.length; there >= 0; there -= 1) {
    const place = find(root, all.slice(0, there));
    if (place === "missing") continue;
    if ("blocked" in place) return undefined;
    return [relative(root, place.at), ...all.slice(there)].join("/").replaceAll(sep, "/");
  }
  return undefined;
}

/** The folder of one run. */
export class Store {
  /** Its path from the repository's root, as a person knows it. */
  readonly folder: string;
  /** Whether git may show what is in it. */
  readonly isSeenByGit: boolean;
  private readonly at: string;
  private readonly records: number;

  constructor(folder: string, at: string, records: number, isSeenByGit: boolean) {
    this.folder = folder;
    this.at = at;
    this.records = records;
    this.isSeenByGit = isSeenByGit;
  }

  /** Throws when the whole line can't be written. */
  add(line: string): void {
    onDisk(this.records, line);
  }

  /** The bytes of all records, as anybody would read them. */
  read(): Buffer {
    return readFileSync(join(this.at, RECORDS));
  }

  /** Whole or not at all. */
  report(text: string): void {
    const part = join(this.at, `${REPORT}.part`);
    const file = openSync(part, "ax");
    try {
      onDisk(file, text);
    } finally {
      closeSync(file);
    }
    const report = join(this.at, REPORT);
    if (existsSync(report)) throw new Error(`there is a ${REPORT} already`);
    renameSync(part, report);
  }

  close(): void {
    closeSync(this.records);
  }
}

function onDisk(file: number, text: string): void {
  const { error } = fill(file, text);
  if (error !== undefined) throw error;
  fsyncSync(file);
}

/**
 * Makes the folder of a run, with the first line of its records in it. The name
 * is `taken` when another run has it.
 */
export function create(
  root: string,
  { results, eval: id }: Where,
  run: string,
  firstLine: string,
): Store | "taken" | Failure {
  const made = write(root, ignored(results));
  if (typeof made === "object" && "failed" in made) return made;
  const above = makeFolder(root, [...names(results), ...names(id)]);
  if ("failed" in above) return above;
  const at = join(above.at, run);
  const folder = `${results}/${id}/${run}`;
  try {
    mkdirSync(at);
  } catch (error) {
    return isThere(error) ? "taken" : notWritten({ path: folder }, error);
  }
  let records: number;
  try {
    records = openSync(join(at, RECORDS), "ax");
  } catch (error) {
    rmdirSync(at);
    return notWritten({ path: `${folder}/${RECORDS}` }, error);
  }
  const store = new Store(folder, at, records, isSeenByGit(root, results, join(at, RECORDS)));
  store.add(firstLine);
  return store;
}

/** Git ignores what the `.gitignore` says, unless somebody wrote another one. */
function isSeenByGit(root: string, results: string, records: string): boolean {
  if (!isInARepository(root)) return false;
  const asked = git(root, ["check-ignore", "--quiet", "--", records]);
  if (asked?.status === 0) return false;
  // It may have no answer. When it says no, the file says so too.
  const text = readFileSync(join(root, ignored(results).path), "utf8");
  const lines = text.split(/\r?\n/).map((line) => line.trimEnd());
  return !lines.includes("*") || lines.some((line) => line.startsWith("!"));
}

/** Asked of the disk, because git may refuse to answer for other reasons. */
function isInARepository(folder: string): boolean {
  if (existsSync(join(folder, ".git"))) return true;
  const above = dirname(folder);
  return above !== folder && isInARepository(above);
}
