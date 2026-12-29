// Keeps the records of a run on the disk. Nothing that is there is changed or
// removed, and every line is on the disk before the run goes on.
import {
  type BigIntStats,
  closeSync,
  type Dirent,
  existsSync,
  fstatSync,
  fsyncSync,
  lstatSync,
  mkdirSync,
  openSync,
  readdirSync,
  readFileSync,
  readSync,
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
  const path = quoted([...names(results), ...other.names].join("/"));
  const why = other.isClosed
    ? `${path} can't be opened, so it may hold something that no run made. Let whoever runs Sonometer open it`
    : `${path} isn't in the folder of a run. Move that out of it`;
  return {
    failed: `A run can't write to the results folder ${quoted(results)}, because git leaves out everything in it, and ${why}, or write another folder as \`results\` in \`.sonometer/sonometer.toml\`.`,
  };
}

/** What a system puts into any folder that a person opens. */
const OF_THE_SYSTEM = [".DS_Store", "Thumbs.db", "desktop.ini"];

/** The id of a run, which names its folder: when it began, and four letters. */
export const idOf = (at: string, letters: string) => `${at.replace(/[-:]/g, "")}-${letters}`;
// Without this one, a run would refuse the folder that holds the run before it.
const RUN = /^\d{8}T\d{6}Z-[a-z]{4}$/;

/** What stands in the way, with the names that lead to it. */
type Other = { names: string[]; isClosed: boolean };

/**
 * The first thing in a results folder that is not in the folder of a run,
 * whoever knows of it. Runs are in `<project>/<eval>/<run>`, and what else is in
 * the folder of a run is not looked at. A folder with nothing in it hides
 * nothing.
 */
function notOfARun(at: string, above: string[] = []): Other | undefined {
  let all: Dirent[];
  try {
    all = readdirSync(at, { withFileTypes: true });
  } catch {
    return { names: above, isClosed: true };
  }
  const isNamedAsARun = above.length === 3 && RUN.test(above[2] ?? "");
  if (isNamedAsARun && all.some((it) => it.name === RECORDS)) return undefined;
  for (const it of all) {
    if (OF_THE_SYSTEM.includes(it.name)) continue;
    if (above.length === 0 && it.name === ".gitignore") continue;
    const path = [...above, it.name];
    const other = it.isDirectory()
      ? notOfARun(join(at, it.name), path)
      : { names: path, isClosed: false };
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
  private readonly made: BigIntStats;
  private isCut = false;

  constructor(folder: string, at: string, records: number, isSeenByGit: boolean) {
    this.folder = folder;
    this.at = at;
    this.records = records;
    this.isSeenByGit = isSeenByGit;
    this.made = lstatSync(at, { bigint: true });
  }

  /**
   * Throws when the whole line can't be written. Then it takes no other one,
   * because that would stand on the same line as a part of this one.
   */
  add(line: string): void {
    if (this.isCut) throw new Error("the record before this one is not whole");
    this.isCut = true;
    onDisk(this.records, line);
    this.isCut = false;
  }

  /** The bytes of all records, from the file that they were written to. */
  read(): Buffer {
    const bytes = Buffer.alloc(fstatSync(this.records).size);
    let count = 0;
    while (count < bytes.length) {
      const more = readSync(this.records, bytes, count, bytes.length - count, count);
      if (more === 0) break;
      count += more;
    }
    return bytes.subarray(0, count);
  }

  /** Whole or not at all. */
  report(text: string): void {
    // Something else may have taken its place, and it may lead elsewhere.
    const now = lstatSync(this.at, { bigint: true });
    if (now.ino !== this.made.ino || now.dev !== this.made.dev) {
      throw new Error("the folder isn't the one that the run made");
    }
    const part = join(this.at, `${REPORT}.part`);
    const file = openSync(part, "ax");
    try {
      onDisk(file, text);
    } finally {
      closeSync(file);
    }
    const report = join(this.at, REPORT);
    if (lstatSync(report, { throwIfNoEntry: false }) !== undefined) {
      throw new Error(`there is a ${REPORT} already`);
    }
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
  where: Where,
  definitions: Folder<Definitions>,
  { run, firstLine }: { run: string; firstLine: string },
): Store | "taken" | Failure {
  const { results, eval: id } = where;
  // Somebody may have put a file there since it was asked, and the file that is
  // written now would hide it.
  const inTheWay = look(root, where, definitions);
  if (inTheWay !== undefined) return inTheWay;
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
  const path = `${folder}/${RECORDS}`;
  let records: number;
  try {
    records = openSync(join(at, RECORDS), "ax+");
  } catch (error) {
    rmdirSync(at);
    return notWritten({ path }, error);
  }
  const store = new Store(folder, at, records, isSeenByGit(root, results, at));
  try {
    store.add(firstLine);
  } catch (error) {
    store.close();
    return notWritten({ path }, error, "No trial was played. Delete the folder of this run.");
  }
  return store;
}

/** Whether git may show the records in this folder, which is a real path. */
function isSeenByGit(root: string, results: string, at: string): boolean {
  if (!isInARepository(at)) return false;
  const asked = git(at, ["check-ignore", "--quiet", "--", RECORDS]);
  if (asked?.status === 0) return false;
  if (asked?.status === 1) return true;
  // It has no answer. What a link leads to isn't below the file that a run
  // writes, and otherwise that file says it.
  const place = find(root, names(results));
  if (typeof place === "object" && "at" in place && !at.startsWith(join(place.at, sep))) {
    return true;
  }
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
