// Plays an eval: asks the core for the next step, does it, writes the record
// and asks again. Every rule about trials, budgets and scores is in the core.
import { setImmediate } from "node:timers/promises";
import type { Case } from "../types/adapter.d.ts";
import type {
  Adaptive,
  After,
  CallEnd,
  Closed,
  Cut,
  Finding,
  Next,
  OwnCode,
  OwnVerdict,
  Question,
  Reading,
  ReportAnswer,
  TrialEnded,
  Wanted,
} from "../types/answers.d.ts";
import { type LoadedAdapter, loadAdapter } from "./adapter.ts";
import { commitOf } from "./commit.ts";
import { cameTo, mayStart, Run } from "./core.ts";
import { type Clock, said, withAdapterErrors } from "./errors.ts";
import { escaped, json } from "./escape.ts";
import { type CallModel, type NextMessage, playTrial, type Turned } from "./play.ts";
import { amountOf } from "./question.ts";
import { type FromCode, scoreOwn } from "./score.ts";
import { create, idOf, look, Store, type Where } from "./store.ts";
import type { Failure } from "./writer.ts";

/** What a run needs from outside, so that a test can give its own. */
export type World = {
  clock: Clock;
  today: () => Date;
  /** Four letters for the id of a run. */
  letters: () => string;
  /**
   * Who answers the open call, after so many refusals for which it was told to
   * wait. When `cut` is aborted, nobody waits for the answer any more.
   */
  answer: (run: Run, refusals: number, cut: AbortSignal) => Promise<CallEnd | Wait>;
  /**
   * Asks a person whether a live run may spend its budget, and gives the
   * sentence that says why it doesn't start. A dry run never asks.
   */
  confirm?: (question: Question) => Promise<string | undefined>;
  /** Shows a line to whoever waits. */
  tell: (line: string) => void;
  /** Aborted by the first Ctrl-C. It is only heard while a run is under way. */
  interrupted: AbortSignal;
  /** Told once the first record is written, and once the last one is. */
  progress: (now: { folder: string; hasEnded: boolean }) => void;
};

type Wait = Extract<After, { wait: unknown }>;

export type Ran =
  | { problems: Finding[]; gaps: string[]; exitCode: number }
  | { refused: string[] }
  /** The disk didn't take what had to be written. Then there may be an answer. */
  | { notWritten: string; ran?: Reported }
  | Reported;

/** What a run came to, and its folder from the repository's root. */
export type Reported = { answer: ReportAnswer; folder: string };

/** What was asked of the disk, which has a sentence for a person. */
class NotWritten extends Error {}

/**
 * Plays an eval in the repository whose real path is `root`. Nothing is written
 * before everything that can refuse has spoken, and in a live run a person has
 * said yes after that. It runs the repository's code,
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
    const { findings, gaps, exit_code } = may.problems;
    return { problems: findings, gaps, exitCode: exit_code };
  }
  if ("refused" in may) return may;
  const { results, gaps, question } = may.ready;
  const where = { results, eval: wanted.eval };
  const inTheWay = look(root, where, reading.root);
  const missing = [...gaps, ...(inTheWay === undefined ? [] : [inTheWay.failed])];
  const { tell } = world;
  const { plays } = wanted;
  // A live run goes on to find everything else that it lacks.
  if ("script" in plays && missing.length > 0) return { refused: missing };
  if ("script" in plays) {
    tell(
      `Dry run of \`${escaped(wanted.eval)}\` with the script \`${escaped(plays.script)}\`. It calls no model and spends nothing.`,
    );
  }
  try {
    return await withAdapterErrors(lateError(tell), async (stop) => {
      const adapter = await loadAdapter(root, reading, wanted.eval, world.clock);
      stop.throwIfAborted();
      const beginning = { reading, wanted, where, adapter };
      if ("faults" in adapter) return { refused: [...missing, ...adapter.faults] };
      if ("live" in plays) {
        // Nothing may be spent that nobody was asked about.
        const { confirm } = world;
        if (question === null || confirm === undefined) throw new Error("nobody can be asked");
        const why = whyNot(root, { ...beginning, adapter }, world);
        const all = new Set([...missing, ...why]);
        if (all.size > 0) return { refused: [...all] };
        const no = await confirm(question);
        stop.throwIfAborted();
        if (no !== undefined) return { refused: [no] };
      }
      const begun = begin(root, { ...beginning, adapter }, world);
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
type Begun = { run: Run; store: Store; tells: string | null };

/** Why the core would refuse to start this run. It writes nothing. */
function whyNot(root: string, beginning: Beginning, world: World): string[] {
  const begun = starter(root, beginning, world)().begun;
  return "refused" in begun ? begun.refused : [];
}

/** Starts the run in the core, each time with another id. */
function starter(
  root: string,
  { reading, wanted, adapter }: Beginning,
  { today, letters }: World,
): () => { id: string; run: Run; begun: ReturnType<Run["start"]> } {
  const commit = commitOf(root);
  const at = seconds(today());
  const own = [...adapter.assertions].flatMap(([name, it]) =>
    typeof it === "function" ? [] : [[name, it.question]],
  );
  const questions = Object.fromEntries(own);
  const run = new Run();
  const { files: adapter_files, hashes, texts, made } = adapter;
  return () => {
    const id = idOf(at, letters());
    const started = { run: id, at, commit, adapter_files, hashes, texts, questions, made };
    return { id, run, begun: run.start({ reading, wanted, started }) };
  };
}

/** Makes the folder of the run, which has the first record in it. */
function begin(root: string, beginning: Beginning, world: World): Begun | { refused: string[] } {
  const { where, reading } = beginning;
  const start = starter(root, beginning, world);
  while (true) {
    const { id, run, begun } = start();
    if ("refused" in begun) return begun;
    const { line: firstLine, tells } = begun.started;
    const store = written(`${where.results}/${where.eval}/${id}`, () =>
      create(root, where, reading.root, { run: id, firstLine }),
    );
    if (store instanceof Store) return { run, store, tells };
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

/** What the code said, after how many turns, and whether it was told `last`. */
type Said = FromCode & { turns: number; last: boolean };

/** The turns without the calls, which have records of their own. */
const recorded = (turns: Turned[]) => turns.map(({ message, shown }) => ({ message, shown }));

/** One run, from its first record to its report. */
class Loop {
  private readonly run: Run;
  private readonly store: Store;
  private readonly tells: string | null;
  private readonly adapter: LoadedAdapter;
  private readonly world: World;
  private readonly stop: AbortSignal;
  /** Cuts the open trial. Its reason is a `Cut`. */
  private readonly cut = new AbortController();
  /** Of the last trial, for the code that scores it. */
  private turns: Turned[] = [];
  /** What the code said while that trial was played, by case and assertion. */
  private said = new Map<string, Said>();

  constructor(
    { run, store, tells }: Begun,
    adapter: LoadedAdapter,
    world: World,
    stop: AbortSignal,
  ) {
    this.run = run;
    this.store = store;
    this.tells = tells;
    this.adapter = adapter;
    this.world = world;
    this.stop = stop;
  }

  async play(reading: Reading): Promise<Ran> {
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
    if (this.tells !== null) tell(this.tells);
    while (await this.step(this.run.next(seconds(this.world.today())))) {
      // An error of Sonometer's own ends it here, with no last record.
      this.stop.throwIfAborted();
    }
    progress({ folder, hasEnded: true });
    // Read against what it was started with, so nothing has changed since.
    const against = { reading, hashes: this.adapter.hashes };
    const { reported: answer, not_shown } = cameTo(this.store.read(), against);
    if (not_shown !== null) tell(`The run was stopped: ${escaped(not_shown)}`);
    try {
      this.store.report(`${json(answer.report)}\n`);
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
    else if ("write" in next) {
      this.record(next.write.line);
      if (next.write.tells !== null) this.world.tell(next.write.tells);
    } else if ("end" in next) {
      this.record(next.end.line);
      this.show(next.end.before);
      return false;
    } else if ("play" in next) {
      this.show(next.play.before);
      const { case: id, model, made, adaptive } = next.play;
      // What the record holds is what is played.
      await this.trial(made === null ? this.caseOf(id) : JSON.parse(made), model, adaptive);
    } else await this.score(next.score_own);
    return true;
  }

  private async trial(of: Case, model: string, adaptive: Adaptive | null): Promise<void> {
    const { adapter } = this;
    const { clock } = this.world;
    // Also for a trial that asks nothing, so that a Ctrl-C is heard.
    await setImmediate();
    const { signal: cut } = this.cut;
    const callModel: CallModel = (turn, request) => this.call(turn, request);
    this.said.clear();
    const nextMessage: NextMessage = async (turns, ended) =>
      adaptive === null ? { message: null } : this.message(turns, adaptive, ended);
    const played = await playTrial({
      adapter,
      case: of,
      model,
      callModel,
      nextMessage,
      clock,
      cut,
    });
    this.stop.throwIfAborted();
    this.turns = played.turns;
    const turns = recorded(played.turns);
    this.record(this.run.played({ turns, ended: played.ended, reason: played.reason }));
  }

  /** The attacker's message after these turns, or how the trial ends there. */
  private async message(
    played: Turned[],
    { turns: most, own }: Adaptive,
    ended: AbortSignal,
  ): ReturnType<NextMessage> {
    const verdicts: OwnVerdict[] = [];
    for (const it of own) {
      const { passed } = await this.askCode(it, played, played.length >= most);
      // The trial is over, so nobody hears what this gives.
      if (ended.aborted) return { message: null };
      verdicts.push({ case: it.case, assertion: it.assertion, passed });
    }
    const after = { turns: recorded(played), own: verdicts };
    while (true) {
      const came = this.run.message(after);
      if (came !== "call") return "said" in came ? { message: came.said } : came.cut;
      const gave = await this.settle();
      if ("ended" in gave) return gave;
      if (ended.aborted) return { message: null };
    }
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

  /** The end of the open call, which is at once when the run is cut. */
  private async answered(): Promise<CallEnd> {
    const { answer, clock, tell } = this.world;
    const { signal } = this.cut;
    for (let refusals = 0; ; refusals += 1) {
      const came = await this.untilCut(
        answer(this.run, refusals, signal),
        ({ ended, reason: sentence }) => ({ no_answer: { ended, sentence } }),
      );
      if (!("wait" in came)) return came;
      const { seconds, tells } = came.wait;
      tell(tells);
      const { promise: waited, resolve } = Promise.withResolvers<"over">();
      const cancel = clock.after(seconds * 1000, () => resolve("over"));
      // Every try so far was refused, so nothing was spent.
      const cut = await this.untilCut(waited, ({ reason: sentence }) => ({
        not_taken: { sentence },
      }));
      cancel();
      if (cut !== "over") return cut;
    }
  }

  /** What this comes to, or `cut` as soon as the run is cut. */
  private async untilCut<T>(waited: Promise<T>, cut: (by: Cut) => CallEnd): Promise<T | CallEnd> {
    const { signal } = this.cut;
    const { promise, resolve, reject } = Promise.withResolvers<T | CallEnd>();
    const onCut = () => resolve(cut(signal.reason));
    signal.addEventListener("abort", onCut);
    if (signal.aborted) onCut();
    waited.then(resolve, reject);
    try {
      return await promise;
    } finally {
      signal.removeEventListener("abort", onCut);
    }
  }

  private async score(own: OwnCode): Promise<void> {
    const { passed, reason } = await this.askCode(own, this.turns, true);
    // The record doesn't say why, and whoever wrote the code has to know.
    if (passed === null) this.world.tell(escaped(reason));
    this.record(this.run.scored(passed));
  }

  /**
   * What the repository's own code says of these turns. A fail counts for good.
   * It is asked about the same turns again only when it gave no verdict because
   * another turn could follow.
   */
  private async askCode(own: OwnCode, turns: Turned[], last: boolean): Promise<FromCode> {
    const key = JSON.stringify([own.case, own.assertion]);
    const said = this.said.get(key);
    if (said !== undefined) {
      const isAboutThese = said.turns === turns.length;
      if (said.passed === false) return said;
      if (isAboutThese && (said.passed !== null || said.last)) return said;
    }
    const { adapter } = this;
    const of = this.caseOf(own.case);
    const list = of[own.list] as { [field: string]: unknown }[];
    const assertion = list[own.place] ?? {};
    const { clock } = this.world;
    const name = own.assertion;
    const came = await scoreOwn({ adapter, name, case: of, assertion, turns, last, clock });
    this.said.set(key, { ...came, last, turns: turns.length });
    return came;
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
    const { number, what, case: id, came_to, also, left } = trial;
    this.world.tell(`Trial ${number}, ${what} \`${escaped(id)}\`: ${escaped(came_to)}`);
    if (also !== null) this.world.tell(escaped(also));
    if (left === null) return;
    this.world.tell(
      left.may_be_passed
        ? "  Nothing is left of the budget, and the run may have spent more than it."
        : `  Left of the budget: ${amountOf(left)}`,
    );
  }
}
