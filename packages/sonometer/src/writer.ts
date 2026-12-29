// Writes what `sonometer init` adds to a repository, and makes the folders of a
// run. It never changes what is there, never leaves the repository, and looks
// again just before each write and just after it, because somebody else may be
// writing too.
import { isUtf8 } from "node:buffer";
import {
  closeSync,
  constants,
  fstatSync,
  ftruncateSync,
  lstatSync,
  mkdirSync,
  openSync,
  readFileSync,
  unlinkSync,
  writeSync,
} from "node:fs";
import { join } from "node:path";
import type { Differences } from "../types/answers.d.ts";
import { addition, differences } from "./core.ts";
import { escaped } from "./escape.ts";
import { find } from "./places.ts";

/** Something that the repository should have. A path has `/` between its names. */
export type Step = { path: string } & ({ folder: true } | { text: string } | { line: string });

/** What was found, or done. `failed` is a sentence that also says what to do. */
export type Result =
  | "to_do"
  | "there"
  | "written"
  | { differs: Differences | "empty" | "not_text" }
  | { failed: string };

export type Failure = { failed: string };

/** What a step finds, without changing anything. */
export function look(root: string, step: Step): Result {
  if (step.path === ".gitignore" && "line" in step && isLink(join(root, step.path))) {
    return {
      failed: `\`.gitignore\` is a link, and git doesn't read a link of that name. Put a file there that holds this line: ${quoted(step.line)}.`,
    };
  }
  const names = step.path.split("/");
  const above = folderAt(root, names.slice(0, -1));
  if (above === "missing") return "to_do";
  if ("failed" in above) return above;
  if ("folder" in step) {
    const folder = folderAt(root, names);
    if (folder === "missing") return "to_do";
    return "failed" in folder ? folder : "there";
  }
  const place = find(root, names);
  if (place === "missing") return "to_do";
  if ("blocked" in place) return inTheWay(step.path, place.blocked);
  // Reading from a pipe would wait for ever.
  if (!place.stats.isFile()) return inTheWay(step.path, "not_a_file");
  let bytes: Buffer;
  try {
    bytes = readFileSync(place.at);
  } catch {
    return inTheWay(step.path, "cannot_open");
  }
  if ("line" in step) {
    const added = toAdd(bytes, step);
    if (added === undefined) return "there";
    return typeof added === "string" ? "to_do" : added;
  }
  if (!isUtf8(bytes)) return { differs: "not_text" };
  if (bytes.length === 0 && step.text !== "") return { differs: "empty" };
  const found = differences({ there: decoded(bytes), wanted: step.text });
  const isSame = found.only_there.length === 0 && found.only_wanted.length === 0;
  return isSame ? "there" : { differs: found };
}

/** Does a step, unless it finds that there is nothing to do any more. */
export function write(root: string, step: Step): Result {
  const before = look(root, step);
  if (before !== "to_do") return before;
  const names = step.path.split("/");
  const name = names.at(-1) ?? "";
  try {
    const above = makeFolder(root, "folder" in step ? names : names.slice(0, -1));
    if ("failed" in above) return above;
    if ("folder" in step) return "written";
    const place = "line" in step ? find(root, names) : "missing";
    if ("line" in step && place !== "missing") {
      if ("blocked" in place) return inTheWay(step.path, place.blocked);
      const appended = append(place.at, step);
      if (appended !== "written") return appended;
    } else {
      const text = "text" in step ? step.text : (addition({ there: "", line: step.line }) ?? "");
      const failure = create(join(above.at, name), step, text);
      if (failure !== undefined) return failure;
    }
  } catch (error) {
    // Somebody else made it in the meantime, so it is theirs.
    if (!isThere(error)) return notWritten(step, error);
    const after = look(root, step);
    return after === "to_do" ? changed(step) : after;
  }
  const after = look(root, step);
  if (after === "there") return "written";
  // A file that differs now was made here, and somebody else added to it at once.
  return typeof after === "object" && "failed" in after ? after : changed(step);
}

/** A new file. When it can't be filled, it is removed again if it is still only ours. */
function create(path: string, step: Step, text: string): Failure | undefined {
  // It fails when anything is there, a link too, and always writes at the end.
  const file = openSync(path, "ax");
  try {
    const { error, count } = fill(file, text);
    if (error === undefined) return undefined;
    return removeOurs(file, path, count)
      ? notWritten(step, error)
      : notWritten(
          step,
          error,
          "What is there now may be a part of it. Look at it, and delete it if so.",
        );
  } finally {
    closeSync(file);
  }
}

function removeOurs(file: number, path: string, count: number): boolean {
  try {
    // Windows gives file numbers that an ordinary number can't hold exactly.
    const ours = fstatSync(file, { bigint: true });
    const there = lstatSync(path, { bigint: true });
    if (there.ino !== ours.ino || there.dev !== ours.dev) return false;
    if (there.size !== BigInt(count)) return false;
    unlinkSync(path);
    return true;
  } catch {
    return false;
  }
}

/** Never makes a file, and never follows a link. Windows has no flag for that. */
const TO_APPEND = constants.O_RDWR | constants.O_APPEND | (constants.O_NOFOLLOW ?? 0);

/** Reads and appends through one opening, so that no text can get lost between the two. */
function append(path: string, step: Step & { line: string }): Result {
  const file = openSync(path, TO_APPEND);
  try {
    if (!fstatSync(file).isFile()) return inTheWay(step.path, "not_a_file");
    const bytes = readFileSync(file);
    const added = toAdd(bytes, step);
    if (added === undefined) return "there";
    if (typeof added !== "string") return added;
    const { error, count } = fill(file, added);
    if (error === undefined) return "written";
    return cutBack(file, bytes.length, count)
      ? notWritten(step, error)
      : notWritten(step, error, "A part of the line may be in it.");
  } finally {
    closeSync(file);
  }
}

function cutBack(file: number, length: number, count: number): boolean {
  if (count === 0) return true;
  try {
    if (fstatSync(file).size !== length + count) return false;
    ftruncateSync(file, length);
    return true;
  } catch {
    return false;
  }
}

/** Writes the whole text, or says how many bytes of it were written. */
export function fill(file: number, text: string): { error?: unknown; count: number } {
  const bytes = Buffer.from(text);
  let count = 0;
  try {
    while (count < bytes.length) count += writeSync(file, bytes, count);
    return { count };
  } catch (error) {
    return { error, count };
  }
}

/** What to append, or nothing when the line is there. */
function toAdd(bytes: Buffer, step: Step & { line: string }): string | Failure | undefined {
  // What isn't UTF-8 elsewhere in the file doesn't hide the line.
  const added = addition({ there: decoded(bytes), line: step.line });
  if (added === null) return undefined;
  if (isUtf8(bytes)) return added;
  return {
    failed: `\`${step.path}\` isn't UTF-8 text, so nothing was added to it. Add this line yourself: ${quoted(step.line)}.`,
  };
}

const decoded = (bytes: Buffer) => new TextDecoder().decode(bytes);

/** The folder at the end of these names, or what is in the way on the way there. */
export function folderAt(root: string, names: string[]): "missing" | { at: string } | Failure {
  let at = root;
  for (const end of names.keys()) {
    const path = names.slice(0, end + 1);
    const place = find(root, path);
    if (place === "missing") return place;
    if ("blocked" in place) return inTheWay(path.join("/"), place.blocked);
    if (!place.stats.isDirectory()) return inTheWay(path.join("/"), "not_a_folder");
    at = place.at;
  }
  return { at };
}

export function makeFolder(root: string, names: string[]): { at: string } | Failure {
  let at = root;
  for (const [end, name] of names.entries()) {
    const path = names.slice(0, end + 1);
    if (folderAt(root, path) === "missing") {
      try {
        mkdirSync(join(at, name));
      } catch (error) {
        if (!isThere(error)) return notWritten({ path: path.join("/") }, error);
      }
    }
    const folder = folderAt(root, path);
    if (folder === "missing") return changed({ path: path.join("/") });
    if ("failed" in folder) return folder;
    at = folder.at;
  }
  return { at };
}

const IN_THE_WAY = {
  leads_outside:
    "is a link that leads outside this folder, so nothing was written there. Replace the link with what it leads to.",
  cannot_open:
    "can't be opened, so nothing was compared or written there. If it is a link that leads nowhere, remove it. If not, make sure that you have permission to read it.",
  not_a_folder: "is not a folder, so nothing was written in it. Move it out of the way.",
  not_a_file: "is not a file, so nothing was compared or written there. Move it out of the way.",
};

const inTheWay = (path: string, why: keyof typeof IN_THE_WAY): Failure => ({
  failed: `${quoted(path)} ${IN_THE_WAY[why]}`,
});

export function notWritten(step: { path: string }, error: unknown, more?: string): Failure {
  const why = error instanceof Error ? error.message : String(error);
  const sentence = `${quoted(step.path)} could not be written: ${escaped(why)}.`;
  return { failed: more === undefined ? sentence : `${sentence} ${more}` };
}

const changed = (step: { path: string } | Step): Failure => ({
  failed:
    "line" in step
      ? `${quoted(step.path)} changed while Sonometer was writing, so look whether this line is there on its own: ${quoted(step.line)}.`
      : `${quoted(step.path)} changed while Sonometer was writing, so look at what is there.`,
});

export const quoted = (text: string) => `\`${escaped(text)}\``;

export function isLink(path: string): boolean {
  try {
    return lstatSync(path).isSymbolicLink();
  } catch {
    // Finding the file gives the sentence for what can't be opened.
    return false;
  }
}

export const isThere = (error: unknown) =>
  error instanceof Error && "code" in error && error.code === "EEXIST";
