// The way into Sonometer's rules, which are Rust compiled to WebAssembly.
// Answers cross as JSON text, and their types are generated from the Rust ones.
import type {
  ACall,
  AdapterNeeds,
  AfterATurn,
  AskedRun,
  BeginRun,
  Begun,
  CallEnd,
  CasesNeeded,
  CheckAnswer,
  Closed,
  Cut,
  Definitions,
  Differences,
  Ending,
  EvalsAdapter,
  Folder,
  FromAttacker,
  JudgedAdapter,
  KeptInGit,
  ListAnswer,
  LookedFor,
  MayStart,
  NamedFile,
  Needed,
  Next,
  OneEval,
  Place,
  PlannedIntervals,
  Played,
  PlayedTrial,
  Reading,
  Reply,
  ResultsPlace,
  RunAnswer,
  Setup,
  SourceFile,
  Texts,
  Unscored,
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

/** What an eval needs of its adapter, or `null` when it has a problem of its own. */
export const adapterNeeds = (of: OneEval): AdapterNeeds | null =>
  answered(core.adapter_needs(JSON.stringify(of)));

/** What is wrong with an adapter, or the texts to look for. `null` as above. */
export const judgedAdapter = (of: EvalsAdapter): JudgedAdapter | null =>
  answered(core.judged_adapter(asJson(of)));

/** The request as it is sent, from the JSON of what `ask` was given. */
export const request = (given: string): Reply<string> => JSON.parse(core.request(given));

/** What a trial comes to that has ended for this reason. */
export const ending = (of: Ending): Cut => answered(core.ending(asJson(of)));

/** Why the code of an own assertion gave no verdict. */
export const noVerdict = (of: Unscored): string => answered(core.no_verdict(asJson(of)));

/** Which of the texts that matter in a trial reached the target. */
export const lookedFor = (of: PlayedTrial): LookedFor[] => answered(core.looked_for(asJson(of)));

/** Whether a run may start, before its adapter is loaded. */
export const mayStart = (of: AskedRun): MayStart => answered(core.may_start(JSON.stringify(of)));

/** What a results folder must not hide from git. */
export const keptInGit = (root: Folder<Definitions>): KeptInGit =>
  answered(core.kept_in_git(JSON.stringify(root)));

/** Why nothing can be written to a results folder, when it would hide one. */
export const hides = (of: ResultsPlace): string | null => answered(core.hides(JSON.stringify(of)));

/** What a run came to, by the bytes of its records. A refusal is for a person. */
export const comesTo = (records: Uint8Array, root: Folder<Definitions>): Reply<RunAnswer> =>
  JSON.parse(core.comes_to(records, JSON.stringify(root)));

/**
 * A run that is under way. It says what to do next and gives each line of the
 * records, which has to be on the disk before the next step. Every rule is in
 * the core.
 */
export class Run {
  private readonly run = new core.RunUnderWay();

  /** It may be asked again with another id. */
  start = (of: BeginRun): Begun => answered(this.run.start(asJson(of)));

  /** `now` is the time in UTC, such as `2026-12-28T19:02:00Z`. */
  next = (now: string): Next => answered(this.run.next(now));

  /** Holds the budget for a call. A `Cut` says that it may not go. */
  open = (of: ACall): Cut | null => answered(this.run.open(JSON.stringify(of)));

  /** What the script answers to the open call. */
  scripted = (): CallEnd => answered(this.run.scripted());

  /** The reply that it gives is mended, and everybody gets that one. */
  close = (end: CallEnd): Closed => answered(this.run.close(asJson(end)));

  /** What an adaptive trial goes on with after these turns. */
  message = (of: AfterATurn): FromAttacker => answered(this.run.message(asJson(of)));

  /** The line of the trial that was played. */
  played = (trial: Played): string => answered(this.run.played(asJson(trial)));

  /** The line of the score that the repository's own code gave, or none. */
  scored = (passed: boolean | null): string => answered(this.run.scored(passed ?? undefined));

  /** What the open trial ends with. */
  interrupt = (): Cut => answered(this.run.interrupt());
}

/** The SHA-256 of a file's content. */
export const fileHash = (content: Uint8Array): string => core.file_hash(content);

/**
 * What an adapter gave, as JSON. JavaScript allows half of a letter pair in a
 * text, and writes it as an escape that the core can't read. It throws for what
 * isn't JSON.
 */
export const asJson = (value: unknown): string =>
  JSON.stringify(value).replace(/\\(ud[89a-f][0-9a-f]{2}|.)/g, (written, unit) =>
    unit.length > 1 ? "\ufffd" : written,
  );

/** The types rule out a question that the core can't read, so that one is a bug. */
function answered<T>(text: string): T {
  const reply: Reply<T> = JSON.parse(text);
  if ("refused" in reply) throw new Error(reply.refused);
  return reply.answer;
}
