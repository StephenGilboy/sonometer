// The way into Sonometer's rules, which are Rust compiled to WebAssembly.
// Answers cross as JSON text, and their types are generated from the Rust ones.
import type {
  CasesNeeded,
  CheckAnswer,
  Definitions,
  Differences,
  Folder,
  ListAnswer,
  NamedFile,
  Needed,
  Place,
  PlannedIntervals,
  Reading,
  Reply,
  Setup,
  SourceFile,
  Texts,
} from "../types/answers.d.ts";
import * as core from "../wasm/sonometer_wasm.js";

/** The definition format the core reads. */
export const definitionFormat = (): number => JSON.parse(core.definition_format());

/** Both confidence intervals. Without a rate, they are for when nothing fails. */
export const plannedIntervals = (
  cases: number,
  trials: number,
  rate?: number,
): Reply<PlannedIntervals> => JSON.parse(core.plan_intervals(cases, trials, rate));

/** The cases needed for a cases interval this many points wide or narrower. */
export const casesNeeded = (width: number): Reply<CasesNeeded> =>
  JSON.parse(core.plan_cases_needed(width));

/** The files in `projects/`, by file name. */
export type ProjectFiles = { [name: string]: SourceFile };

/** The catalogue and the repository's own assertions, from its project files. */
export const list = (root: Folder<Folder<ProjectFiles>>): ListAnswer =>
  answered(core.list(JSON.stringify(root)));

/** Every file that the definitions name, by its path from the repository's root. */
export const namedFiles = (root: Folder<Definitions>): NamedFile[] =>
  answered(core.named_files(JSON.stringify(root)));

/** Everything there is to say about a repository's evals before a run. */
export const check = (reading: Reading): CheckAnswer =>
  answered(core.check(JSON.stringify(reading)));

/** What `sonometer init` writes, all but the skills. */
export const setup = (place: Place): Setup => answered(core.setup(JSON.stringify(place)));

/** The lines that only one of two texts has. Two empty lists mean the same text. */
export const differences = (texts: Texts): Differences =>
  answered(core.differences(JSON.stringify(texts)));

/** What to put at the end of a file, or `null` when the line is there. */
export const addition = (needed: Needed): string | null =>
  answered(core.addition(JSON.stringify(needed)));

/** The types rule out a question that the core can't read, so that one is a bug. */
function answered<T>(text: string): T {
  const reply: Reply<T> = JSON.parse(text);
  if ("refused" in reply) throw new Error(reply.refused);
  return reply.answer;
}
