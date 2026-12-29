// Finds the runs on the disk and hands their records to the core. It changes
// nothing, and follows no link that leads outside the repository.
import { readdirSync, readFileSync } from "node:fs";
import type { CheckAnswer, MaybeReport, NoRecords, Reading } from "../types/answers.d.ts";
import { mayLook, noSuchRun, Runs, resultsNotOpened } from "./core.ts";
import { hashesOf, names } from "./hashes.ts";
import { find, type Place } from "./places.ts";
import { isOurs, largest, type Sized, why } from "./stopped.ts";
import { RECORDS, RUN } from "./store.ts";

/** What is in a folder. It is `missing` when nothing is there. */
function list(place: Place): { names: string[] } | NoRecords {
  if (place === "missing") return place;
  if ("blocked" in place) return place.blocked;
  try {
    return { names: readdirSync(place.at) };
  } catch {
    return "cannot_open";
  }
}

/** The records of a run, in a folder that is there. */
function recordsIn(root: string, folder: string[]): Buffer | NoRecords {
  const place = find(root, [...folder, RECORDS]);
  if (place === "missing") return place;
  if ("blocked" in place) return place.blocked;
  // Reading from a pipe would wait for ever.
  if (!place.stats.isFile()) return "cannot_open";
  try {
    return readFileSync(place.at);
  } catch {
    return "cannot_open";
  }
}

/** What the core was handed of the runs so far. It says why the core stopped. */
export type Handed = { largest?: Sized };

function note(handed: Handed, folder: string[], records: Buffer): void {
  const { length: size } = records;
  if (size > (handed.largest?.size ?? 0)) {
    handed.largest = { path: [...folder, RECORDS].join("/"), size };
  }
}

/** Every run of this eval, handed to the core. */
function findRuns(root: string, results: string, id: string, runs: Runs, handed: Handed): void {
  const folder = [...names(results), ...names(id)];
  const found = list(find(root, folder));
  if (found === "missing") return;
  if (typeof found === "string") {
    runs.notOpened(id, undefined, found);
    return;
  }
  for (const run of found.names.filter((name) => RUN.test(name))) {
    const records = recordsIn(root, [...folder, run]);
    if (typeof records === "string") runs.notOpened(id, run, records);
    else {
      note(handed, [...folder, run], records);
      runs.found(id, run, records);
    }
  }
}

/**
 * The answer of `check` with how each eval stands by its runs. Whatever is wrong
 * with those, what the answer says of the definitions stays.
 */
export function withRuns(root: string, reading: Reading, answer: CheckAnswer): CheckAnswer {
  const ids = answer.evals.map(({ id }) => id);
  if (ids.length === 0) return answer;
  const not = (runs_not_looked_at: string) => ({ ...answer, runs_not_looked_at });
  const handed: Handed = {};
  try {
    const may = mayLook(reading);
    if ("refused" in may) return not(may.refused);
    const { results } = may.ready;
    const all = list(find(root, names(results)));
    if (all === "missing") return answer;
    if (typeof all === "string") return not(resultsNotOpened({ results, why: all }));
    const runs = new Runs(reading, results);
    // Two evals with one id are a problem that `check` tells, with one set of runs.
    for (const id of new Set(ids)) findRuns(root, results, id, runs, handed);
    return runs.check(hashesOf(root, runs.files()));
  } catch (error) {
    if (isOurs(error)) throw error;
    const what = why(error, largest(reading, handed.largest));
    return not(`Sonometer stopped while it read the runs, so no run was looked at: ${what}`);
  }
}

export type Asked = { id: string; run: string | undefined };

/** The report that was asked for, or why there is none. */
export function reportOf(
  root: string,
  reading: Reading,
  results: string,
  { id, run }: Asked,
  handed: Handed,
): MaybeReport {
  const all = list(find(root, names(results)));
  if (typeof all === "string" && all !== "missing") {
    return { none: [resultsNotOpened({ results, why: all })] };
  }
  const runs = new Runs(reading, results);
  if (run === undefined) {
    findRuns(root, results, id, runs, handed);
    return runs.newest(id, hashesOf(root, runs.files()));
  }
  const folder = [...names(results), ...names(id)];
  if (find(root, [...folder, run]) === "missing") {
    const there = list(find(root, folder));
    const ids =
      there === "missing"
        ? []
        : typeof there === "string"
          ? null
          : there.names.filter((name) => RUN.test(name));
    return { none: [noSuchRun({ reading, asked: { eval: id, run }, runs: ids })] };
  }
  const records = recordsIn(root, [...folder, run]);
  if (typeof records === "string") return { none: [runs.cannotOpen(id, run, records)] };
  note(handed, [...folder, run], records);
  const opened = runs.open(id, run, records);
  if ("refused" in opened) return { none: [opened.refused] };
  return { reported: runs.opened(hashesOf(root, runs.files())) };
}
