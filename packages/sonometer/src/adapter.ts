// Loads the adapter of an eval, and finds out what it has. The core knows what
// the eval needs, and says what is wrong.
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import type { Adapter, ByCode, Case, Parameters } from "../types/adapter.d.ts";
import type {
  AdapterNeeds,
  FoundAdapter,
  ListedPlace,
  Made,
  OwnEntry,
  Reading,
  Seen,
  SoughtTexts,
} from "../types/answers.d.ts";
import { adapterNeeds, asJson, fileHash, judgedAdapter } from "./core.ts";
import { type Clock, runPiece, said } from "./errors.ts";
import { find } from "./places.ts";

/** What the adapter has for one of the eval's own assertions. */
export type Own = ByCode | { question: string };

export type LoadedAdapter = {
  start: Adapter["start"];
  /** What `control` made of each case that a generated control covers, as JSON text. */
  made: { [id: string]: string };
  /** The eval's own assertions that the adapter has something for. */
  assertions: Map<string, Own>;
  /** Every case that a run plays, by id, whole and with its fields in their order. */
  cases: Map<string, Case>;
  parameters: Parameters;
  /** The texts that have to reach the target. */
  texts: SoughtTexts;
  /** What the adapter lists, and the hash of each of them and of itself, for the digest. */
  files: string[];
  hashes: { [path: string]: string };
  /** How long one piece of its work may take, and the most turns of a trial. */
  seconds: number;
  turns: number;
};

/** The parts of an adapter, each read once. A function keeps its `this`. */
type Parts = {
  start: Adapter["start"] | undefined;
  control: Adapter["control"] | undefined;
  sees: Adapter["sees"] | undefined;
  entries: Map<string, { entry: OwnEntry; own?: Own }>;
  files: string[] | undefined;
};

/** The core has it that both of these separate folders. */
const names = (path: string) => path.split(/[\\/]/);

/** What Node said of a file that it doesn't load. */
function notLoaded(error: unknown): FoundAdapter {
  let has_other_syntax = false;
  try {
    const { code } = error as { code?: unknown };
    has_other_syntax = code === "ERR_UNSUPPORTED_TYPESCRIPT_SYNTAX";
  } catch {
    // Null has no code, and something odd throws when it is asked. Node throws neither.
  }
  return { not_loaded: { said: said(error), has_other_syntax } };
}

function hashed(file: string): string | undefined {
  let content: Buffer;
  try {
    content = readFileSync(file);
  } catch {
    return undefined;
  }
  return fileHash(content);
}

function listedFile(root: string, path: string): { place: ListedPlace; hash?: string } {
  const place = find(root, names(path));
  if (place === "missing") return { place };
  if ("blocked" in place) {
    return { place: place.blocked === "leads_outside" ? "leads_outside" : "cannot_read" };
  }
  // Reading from a pipe would wait for ever.
  const hash = place.stats.isFile() ? hashed(place.at) : undefined;
  return hash === undefined ? { place: "cannot_read" } : { place: "read", hash };
}

/** Whatever stands there, since nothing has checked it yet. */
type Unchecked = { [name: string]: unknown };

/** Runs in the adapter's piece, because reading a part may run its code. */
function partsOf(adapter: Unchecked, own: string[]): Parts {
  const part = <F>(name: string): F | undefined => method<F>(adapter, adapter[name]);
  const { assertions, files } = adapter;
  return {
    start: part<Adapter["start"]>("start"),
    control: part<NonNullable<Adapter["control"]>>("control"),
    sees: part<NonNullable<Adapter["sees"]>>("sees"),
    entries: new Map(own.map((name) => [name, entryOf(assertions, name)])),
    files: files === undefined ? [] : texts(files),
  };
}

const method = <F>(of: unknown, value: unknown): F | undefined =>
  typeof value === "function" ? (value.bind(of) as F) : undefined;

function entryOf(assertions: unknown, name: string): { entry: OwnEntry; own?: Own } {
  // Every object has a `constructor` that nobody wrote.
  if (typeof assertions !== "object" || assertions === null || !Object.hasOwn(assertions, name)) {
    return { entry: "missing" };
  }
  const value = (assertions as Unchecked)[name];
  const byCode = method<ByCode>(assertions, value);
  if (byCode !== undefined) return { entry: "function", own: byCode };
  const question = typeof value === "object" ? (value as Unchecked | null)?.question : undefined;
  return typeof question === "string"
    ? { entry: { question }, own: { question } }
    : { entry: "other" };
}

/** A copy of a list of texts, which the adapter can't change later. */
function texts(value: unknown): string[] | undefined {
  if (!Array.isArray(value)) return undefined;
  const copy = Array.from(value);
  return copy.every((it) => typeof it === "string") ? copy : undefined;
}

/** From the file's own text, because the core puts the fields of a case in another order. */
function casesOf(reading: Reading, { case_file, list, cases }: AdapterNeeds): Map<string, Case> {
  const file = new Map(Object.entries(reading.files)).get(case_file);
  if (typeof file !== "object" || !("text" in file)) throw new Error("the case file is not there");
  const parsed = JSON.parse(file.text);
  const all: Case[] = list === null ? parsed : parsed[list];
  return new Map(Object.entries(cases).map(([id, place]) => [id, all[place] ?? {}]));
}

/** What a function of the adapter came to for one case. */
type OfCase<T> = T | { threw: string } | "too_long";

/** Asks one function of the adapter for each case, one after the other. */
async function ofEach<T>(
  ask: ((of: Case, parameters: Parameters) => Promise<T>) | undefined,
  ids: string[],
  cases: Map<string, Case>,
  { parameters, seconds }: AdapterNeeds,
  clock: Clock,
): Promise<{ [id: string]: OfCase<T> }> {
  const all = new Map<string, OfCase<T>>();
  for (const id of ask === undefined ? [] : ids) {
    const copies = structuredClone({ of: cases.get(id) ?? {}, parameters });
    const came = await runPiece(clock, seconds, () => ask?.(copies.of, copies.parameters));
    if (came === "too_long") {
      all.set(id, came);
      // Every other case would take as long again.
      break;
    }
    all.set(id, "threw" in came ? { threw: said(came.threw) } : (came.gave as T));
  }
  return Object.fromEntries(all);
}

/** The text that has to reach the target, or that there was none. */
const seen = (sees: Adapter["sees"]) =>
  sees &&
  (async (of: Case, parameters: Parameters): Promise<Seen> => {
    const text: unknown = await sees(of, parameters);
    return typeof text === "string" ? { text } : "no_text";
  });

/** The case as JSON text. Writing it may run code of the adapter's own. */
const made = (control: Adapter["control"]) =>
  control &&
  (async (of: Case, parameters: Parameters): Promise<Made> => {
    const returned: unknown = await control(of, parameters);
    try {
      const text: string | undefined = asJson(returned);
      return text === undefined ? "not_json" : { text };
    } catch {
      return "not_json";
    }
  });

/**
 * Loads the adapter of the eval with this full id, or says what is wrong with
 * it. `root` is the real path of the repository, and `reading` what was read
 * there. The eval has to have no problem that `sonometer check` tells. This
 * runs the repository's code, so it runs inside `withAdapterErrors`.
 *
 * It stands last. When this file is cut short, Node then misses the export and
 * doesn't load it. A function that is missing below it would throw in the
 * adapter's piece, and the adapter would be blamed.
 */
export async function loadAdapter(
  root: string,
  reading: Reading,
  evalId: string,
  clock: Clock,
): Promise<LoadedAdapter | { faults: string[] }> {
  const needs = adapterNeeds({ reading, eval: evalId });
  if (needs === null) throw new Error(`the eval ${evalId} can't be run as it stands`);
  const judged = (adapter: FoundAdapter) => {
    const answer = judgedAdapter({ reading, eval: evalId, adapter });
    if (answer === null) throw new Error("`sees` wasn't asked about every case of the eval");
    return answer;
  };
  const faults = (adapter: FoundAdapter) => {
    const answer = judged(adapter);
    if ("sound" in answer) throw new Error("an adapter that wasn't loaded has no fault");
    return answer;
  };

  const place = find(root, names(needs.file));
  if (place === "missing") return faults("missing");
  if ("blocked" in place) return faults(place.blocked);
  if (!place.stats.isFile()) return faults("missing");
  const ownHash = hashed(place.at);
  if (ownHash === undefined) return faults("cannot_open");

  const { seconds, assertions } = needs;
  let isImported = false;
  const loaded = await runPiece(clock, seconds, async () => {
    const { default: adapter } = await import(pathToFileURL(place.at).href);
    isImported = true;
    // A module without one gives `undefined` here, and `module.exports` is one.
    return adapter === undefined || adapter === null ? undefined : partsOf(adapter, assertions);
  });
  if (loaded === "too_long") return faults("too_long");
  if ("threw" in loaded) {
    return faults(isImported ? { not_read: said(loaded.threw) } : notLoaded(loaded.threw));
  }
  const parts = loaded.gave;
  if (parts === undefined) return faults("no_default_export");

  const cases = casesOf(reading, needs);
  const listed = (parts.files ?? []).map((path) => ({ path, ...listedFile(root, path) }));
  const ask = <T>(
    of: ((of: Case, parameters: Parameters) => Promise<T>) | undefined,
    ids: string[],
  ) => ofEach(of, ids, cases, needs, clock);
  const wasSeen = await ask(seen(parts.sees), needs.sees);
  const wasMade = await ask(made(parts.control), needs.controls);
  const answer = judged({
    loaded: {
      has_start: parts.start !== undefined,
      has_control: parts.control !== undefined,
      has_sees: parts.sees !== undefined,
      seen: wasSeen,
      made: wasMade,
      assertions: Object.fromEntries([...parts.entries].map(([name, { entry }]) => [name, entry])),
      files:
        parts.files === undefined
          ? "not_a_list"
          : { paths: listed.map(({ path, place }) => ({ path, place })) },
    },
  });
  if ("faults" in answer) return answer;
  if (parts.start === undefined) throw new Error("an adapter with no `start` has no fault");
  const hashes = listed.flatMap(({ path, hash }) => (hash === undefined ? [] : [[path, hash]]));
  return {
    start: parts.start,
    made: Object.fromEntries(
      Object.entries(wasMade).flatMap(([id, it]) =>
        typeof it === "object" && "text" in it ? [[id, it.text]] : [],
      ),
    ),
    assertions: new Map(
      [...parts.entries].flatMap(([name, { own }]) => (own === undefined ? [] : [[name, own]])),
    ),
    cases,
    parameters: needs.parameters,
    texts: answer.sound,
    files: parts.files ?? [],
    hashes: Object.fromEntries([...hashes, [needs.file, ownHash]]),
    seconds,
    turns: needs.turns,
  };
}
