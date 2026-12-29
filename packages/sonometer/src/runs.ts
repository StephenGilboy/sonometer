// Finds the runs on the disk and hands their records to the core. It changes
// nothing, and follows no link that leads outside the repository.
import { readdirSync, readFileSync } from "node:fs";
import type { MaybeReport, NoRecords, Reading } from "../types/answers.d.ts";
import { noSuchRun, Runs, resultsNotOpened } from "./core.ts";
import { hashesOf, names } from "./hashes.ts";
import { find, type Place } from "./places.ts";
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

/** Every run of this eval, handed to the core. */
export function findRuns(root: string, results: string, id: string, runs: Runs): void {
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
    else runs.found(id, run, records);
  }
}

export type Asked = { id: string; run: string | undefined };

/** The report that was asked for, or why there is none. */
export function reportOf(
  root: string,
  reading: Reading,
  results: string,
  { id, run }: Asked,
): MaybeReport {
  const all = list(find(root, names(results)));
  if (typeof all === "string" && all !== "missing") {
    return { none: [resultsNotOpened({ results, why: all })] };
  }
  const runs = new Runs(reading, results);
  if (run === undefined) {
    findRuns(root, results, id, runs);
    return runs.newest(id, hashesOf(root, runs.files()));
  }
  const folder = [...names(results), ...names(id)];
  if (find(root, [...folder, run]) === "missing") {
    const there = list(find(root, folder));
    const ids = typeof there === "string" ? [] : there.names.filter((name) => RUN.test(name));
    return { none: [noSuchRun({ reading, asked: { eval: id, run }, runs: ids })] };
  }
  const records = recordsIn(root, [...folder, run]);
  if (typeof records === "string") return { none: [runs.cannotOpen(id, run, records)] };
  const opened = runs.open(id, run, records);
  if ("refused" in opened) return { none: [opened.refused] };
  return { reported: runs.opened(hashesOf(root, runs.files())) };
}
