// Plays an eval: asks the core for the next step, does it, writes the record
// and asks again. Every rule about trials, budgets and scores is in the core.
import { setImmediate } from "node:timers/promises";
import type { Case } from "../types/adapter.d.ts";
import type {
  CallEnd,
  Closed,
  Cut,
  Finding,
  Next,
  Reading,
  RunAnswer,
  TrialEnded,
  Wanted,
} from "../types/answers.d.ts";
import { type LoadedAdapter, loadAdapter } from "./adapter.ts";
import { commitOf } from "./commit.ts";
import { comesTo, mayStart, Run } from "./core.ts";
import { type Clock, said, withAdapterErrors } from "./errors.ts";
import { escaped, json } from "./escape.ts";
import { type CallModel, playTrial, type Turned } from "./play.ts";
import { scoreOwn } from "./score.ts";
import { create, idOf, look, Store, type Where } from "./store.ts";
import type { Failure } from "./writer.ts";

/** What a run needs from outside, so that a test can give its own. */
export type World = {
  clock: Clock;
  today: () => Date;
  /** Four letters for the id of a run. */
  letters: () => string;
  /** Who answers the open call. */
  answer: (run: Run) => Promise<CallEnd>;
  /** Shows a line to whoever waits. */
  tell: (line: string) => void;
  /** Aborted by the first Ctrl-C. It is only heard while a run is under way. */
  interrupted: AbortSignal;
  /** Told once the first record is written, and once the last one is. */
  progress: (now: { folder: string; hasEnded: boolean }) => void;
};

export type Ran =
  | { problems: Finding[]; exitCode: number }
  | { refused: string[] }
  /** The disk didn't take what had to be written. Then there may be an answer. */
  | { notWritten: string; ran?: { answer: RunAnswer; folder: string } }
  | { answer: RunAnswer; folder: string };

/** What was asked of the disk, which has a sentence for a person. */
class NotWritten extends Error {}

/**
 * Plays an eval in the repository whose real path is `root`. Nothing is written
 * before everything that can refuse has spoken. It runs the repository's code,
 * and doesn't reject for an error of that.
 */
export async function runEval(
  root: string,
  reading: Reading,
  wanted: Wanted,
  world: World,
): Promise<Ran> {
  const may = mayStart({ reading, wanted });
  if ("problems" in may) {
    return { problems: may.problems.findings, exitCode: may.problems.exit_code };
  }
  if ("refused" in may) return may;
  const where = { results: may.ready.results, eval: wanted.eval };
  const inTheWay = look(root, where, reading.root);
  if (inTheWay !== undefined) return { refused: [inTheWay.failed] };
  const { tell } = world;
  tell(
    `Dry run of \`${escaped(wanted.eval)}\` with the script \`${escaped(wanted.script)}\`. It calls no model and spends nothing.`,
  );
  try {
    return await withAdapterErrors(lateError(tell), async (stop) => {
      const adapter = await loadAdapter(root, reading, wanted.eval, world.clock);
      stop.throwIfAborted();
      if ("faults" in adapter) return { refused: adapter.faults };
      const begun = begin(root, { reading, wanted, where, adapter }, world);
      if (!("store" in begun)) return begun;
      return await new Loop(begun, adapter, world, stop).play(reading);
    });
  } catch (error) {
    if (error instanceof NotWritten) return { notWritten: error.message };
    throw error;
  }
}

/** Tells of an error that no trial can be blamed for any more. */
export const lateError = (tell: World["tell"]) => (error: unknown) =>
  tell(
    `Something that the adapter left running failed later, and no trial counts it: ${escaped(said(error))}`,
  );

type Beginning = { reading: Reading; wanted: Wanted; where: Where; adapter: LoadedAdapter };
type Begun = { run: Run; store: Store };

/** Makes the folder of the run, which has the first record in it. */
function begin(
  root: string,
  { reading, wanted, where, adapter }: Beginning,
  { today, letters }: World,
): Begun | { refused: string[] } {
  const commit = commitOf(root);
  const at = seconds(today());
  const own = [...adapter.assertions].flatMap(([name, it]) =>
    typeof it === "function" ? [] : [[name, it.question]],
  );
  const questions = Object.fromEntries(own);
  const run = new Run();
  while (true) {
    const id = idOf(at, letters());
    const { files: adapter_files, hashes, texts } = adapter;
    const started = { run: id, at, commit, adapter_files, hashes, texts, questions };
    const begun = run.start({ reading, wanted, started });
    if ("refused" in begun) return begun;
    const store = written(`${where.results}/${where.eval}/${id}`, () =>
      create(root, where, reading.root, { run: id, firstLine: begun.line }),
    );
    if (store instanceof Store) return { run, store };
    // Another run began in the same second with the same letters.
    if (store !== "taken") return { refused: [(store as Failure).failed] };
  }
}

/** In UTC, such as `2026-12-28T19:02:00Z`. */
const seconds = (date: Date) => date.toISOString().replace(/\.\d+Z$/, "Z");

/** Without the full stop, for a sentence that goes on or has its own. */
const reason = (error: unknown) => escaped(said(error)).replace(/\.$/, "");

function written<T>(folder: string, write: () => T): T {
  try {
    return write();
  } catch (error) {
    throw new NotWritten(
      `Sonometer can't write to \`${escaped(folder)}\`, so the run stopped: ${reason(error)}. What was recorded before that is still there. Correct this and start another run.`,
    );
  }
}

/** One run, from its first record to its report. */
class Loop {
  private readonly run: Run;
  private readonly store: Store;
  private readonly adapter: LoadedAdapter;
  private readonly world: World;
  private readonly stop: AbortSignal;
  /** Cuts the open trial. Its reason is a `Cut`. */
  private readonly cut = new AbortController();
  /** Of the last trial, for the code that scores it. */
  private turns: Turned[] = [];

  constructor({ run, store }: Begun, adapter: LoadedAdapter, world: World, stop: AbortSignal) {
    this.run = run;
    this.store = store;
    this.adapter = adapter;
    this.world = world;
    this.stop = stop;
  }

  async play({ root }: Reading): Promise<Ran> {
    const { interrupted, progress, tell } = this.world;
    const { folder } = this.store;
    const onInterrupt = () => this.cut.abort(this.run.interrupt());
    const onStop = () => this.cut.abort({ ended: "error", reason: "Sonometer stopped." });
    progress({ folder, hasEnded: false });
    interrupted.addEventListener("abort", onInterrupt);
    this.stop.addEventListener("abort", onStop);
    if (this.store.isSeenByGit) {
      tell(
        `Git may show this run and what was said in it, because a \`.gitignore\` lets it. The run is in \`${escaped(folder)}\`.`,
      );
    }
    while (await this.step(this.run.next(seconds(this.world.today())))) {
      // An error of Sonometer's own ends it here, with no last record.
      this.stop.throwIfAborted();
    }
    progress({ folder, hasEnded: true });
    const reply = comesTo(this.store.read(), root);
    if ("refused" in reply) throw new Error(reply.refused);
    const { answer } = reply;
    const report = `${json(answer)}\n`;
    try {
      this.store.report(report);
    } catch (error) {
      const notWritten = `The run is over, and each of its records was written. Sonometer couldn't write its report, \`report.json\`, to \`${escaped(folder)}\`: ${reason(error)}.`;
      return { notWritten, ran: { answer, folder } };
    }
    this.store.close();
    return { answer, folder };
  }

  /** Does one step, and says whether another one follows. */
  private async step(next: Next): Promise<boolean> {
    if (next === "ended") return false;
    if (next === "call") await this.settle();
    else if ("write" in next) this.record(next.write.line);
    else if ("end" in next) {
      this.record(next.end.line);
      this.show(next.end.before);
      return false;
    } else if ("play" in next) {
      this.show(next.play.before);
      await this.trial(this.caseOf(next.play.case));
    } else await this.score(next.score_own);
    return true;
  }

  private async trial(of: Case): Promise<void> {
    const { adapter } = this;
    const { clock } = this.world;
    // Also for a trial that asks nothing, so that a Ctrl-C is heard.
    await setImmediate();
    const { signal: cut } = this.cut;
    const callModel: CallModel = (turn, request) => this.call(turn, request);
    const nextMessage = async () => ({ message: null });
    const played = await playTrial({ adapter, case: of, callModel, nextMessage, clock, cut });
    this.stop.throwIfAborted();
    this.turns = played.turns;
    const turns = played.turns.map(({ message, shown }) => ({ message, shown }));
    this.record(this.run.played({ turns, ended: played.ended, reason: played.reason }));
  }

  private async call(turn: number, request: string): ReturnType<CallModel> {
    const refused = this.run.open({ turn, request });
    if (refused !== null) return refused;
    return await this.settle();
  }

  /** Has the open call answered, and records it. */
  private async settle(): Promise<Closed["gave"]> {
    const { line, gave } = this.run.close(await this.answered());
    this.record(line);
    return gave;
  }

  /** The end of the open call, which is at once when the trial is cut. */
  private async answered(): Promise<CallEnd> {
    const { signal } = this.cut;
    const { promise, resolve, reject } = Promise.withResolvers<CallEnd>();
    const onCut = () => {
      const { ended, reason: sentence }: Cut = signal.reason;
      resolve({ no_answer: { ended, sentence } });
    };
    signal.addEventListener("abort", onCut);
    this.world.answer(this.run).then(resolve, reject);
    try {
      return await promise;
    } finally {
      signal.removeEventListener("abort", onCut);
    }
  }

  private async score(own: { case: string; assertion: string; list: string; place: number }) {
    const { adapter, turns } = this;
    const of = this.caseOf(own.case);
    const list = of[own.list] as { [field: string]: unknown }[];
    const assertion = list[own.place] ?? {};
    const { clock, tell } = this.world;
    const name = own.assertion;
    const { passed, reason } = await scoreOwn({ adapter, name, case: of, assertion, turns, clock });
    // The record doesn't say why, and whoever wrote the code has to know.
    if (passed === null) tell(escaped(reason));
    this.record(this.run.scored(passed));
  }

  private caseOf(id: string): Case {
    const of = this.adapter.cases.get(id);
    if (of === undefined) throw new Error(`the case ${id} is not there`);
    return of;
  }

  private record(line: string): void {
    written(this.store.folder, () => this.store.add(line));
  }

  private show(trial: TrialEnded | null): void {
    if (trial === null) return;
    const { number, case: id, came_to } = trial;
    this.world.tell(`Trial ${number}, case \`${escaped(id)}\`: ${escaped(came_to)}`);
  }
}
