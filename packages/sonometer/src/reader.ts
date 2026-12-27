// The one reader of `.sonometer/` that every command shares. It opens only
// what it should, never writes, and says of everything that it couldn't read
// that it couldn't. What the files say is for the core to judge.
import { readdirSync, readFileSync, realpathSync } from "node:fs";
import type {
  Blocked,
  DataFile,
  Definitions,
  Folder,
  Reading,
  SourceFile,
} from "../types/answers.d.ts";
import { namedFiles, type ProjectFiles } from "./core.ts";
import { find } from "./places.ts";
import { readToml } from "./toml.ts";

const ROOT = ".sonometer";
const CANNOT_OPEN: { blocked: Blocked } = { blocked: "cannot_open" };

/** Only the project files of the repository in this folder. */
export function readProjects(folder: string): Folder<Folder<ProjectFiles>> {
  const root = realpathSync(folder);
  return openFolder(root, [ROOT], () => projects(root));
}

/** All of `.sonometer/` in this folder, and the files that it names. */
export function readRepository(folder: string): Reading {
  const root = realpathSync(folder);
  const definitions = openFolder(
    root,
    [ROOT],
    (): Definitions => ({
      sonometer: sourceFile(readText(root, [ROOT, "sonometer.toml"])),
      requirements: sourceFile(readText(root, [ROOT, "requirements.toml"])),
      projects: projects(root),
      exceptions: sourceFile(readText(root, [ROOT, "exceptions.toml"])),
    }),
  );
  return { root: definitions, files: dataFiles(root, definitions) };
}

function openFolder<T>(root: string, names: string[], open: (at: string) => T): Folder<T> {
  const place = find(root, names);
  if (place === "missing" || "blocked" in place) return place;
  return place.stats.isDirectory() ? { open: open(place.at) } : CANNOT_OPEN;
}

function projects(root: string): Folder<ProjectFiles> {
  const names = openFolder(root, [ROOT, "projects"], list);
  if (names === "missing" || "blocked" in names) return names;
  if (names.open === undefined) return CANNOT_OPEN;
  const files = names.open
    .filter((name) => name.endsWith(".toml"))
    .flatMap((name): [string, SourceFile][] => {
      const text = readText(root, [ROOT, "projects", name]);
      if (text === "folder") return [];
      // It was listed, so it is there.
      // On Windows, a name can hold what the core refuses as text.
      return [[name.toWellFormed(), text === "missing" ? CANNOT_OPEN : sourceFile(text)]];
    });
  return { open: Object.fromEntries(files) };
}

function list(folder: string): string[] | undefined {
  try {
    return readdirSync(folder);
  } catch {
    return undefined;
  }
}

/** Every file that the definitions name and that is there, by its path. */
function dataFiles(root: string, definitions: Folder<Definitions>): Reading["files"] {
  const named = namedFiles(definitions);
  const toRead = new Set(named.filter(({ kind }) => kind !== "adapter").map(({ path }) => path));
  const files = [...new Set(named.map(({ path }) => path))].flatMap(
    (path): [string, DataFile][] => {
      // The core has it that both of these separate folders.
      const names = path.split(/[\\/]/);
      const file = toRead.has(path) ? dataFile(readText(root, names)) : adapter(root, names);
      return file === undefined ? [] : [[path, file]];
    },
  );
  return Object.fromEntries(files);
}

/** An adapter is never opened. When nobody can tell that it is there, it isn't found. */
function adapter(root: string, names: string[]): DataFile | undefined {
  const place = find(root, names);
  if (place === "missing") return undefined;
  const isThere = "blocked" in place ? place.blocked === "leads_outside" : place.stats.isFile();
  return isThere ? "not_opened" : undefined;
}

type Text = "missing" | "folder" | "not_text" | { blocked: Blocked } | { text: string };

function readText(root: string, names: string[]): Text {
  const place = find(root, names);
  if (place === "missing" || "blocked" in place) return place;
  if (place.stats.isDirectory()) return "folder";
  // Reading from a pipe would wait for ever.
  if (!place.stats.isFile()) return CANNOT_OPEN;
  let bytes: Buffer;
  try {
    bytes = readFileSync(place.at);
  } catch {
    return CANNOT_OPEN;
  }
  try {
    // Node's usual way replaces what isn't UTF-8 without a word.
    return { text: new TextDecoder("utf-8", { fatal: true }).decode(bytes) };
  } catch {
    return "not_text";
  }
}

function sourceFile(text: Text): SourceFile {
  if (text === "folder") return CANNOT_OPEN;
  if (text === "not_text") return { not_toml: { line: null } };
  if (text === "missing" || "blocked" in text) return text;
  const toml = readToml(text.text);
  return "json" in toml ? toml : { not_toml: toml };
}

function dataFile(text: Text): DataFile | undefined {
  if (text === "missing") return undefined;
  return text === "folder" ? CANNOT_OPEN : text;
}
