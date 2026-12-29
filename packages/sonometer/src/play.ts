// Plays one trial through an adapter. What goes wrong in the adapter is the
// trial's reason for being incomplete, and never stops the run.
import type { Case, PlayedTurn, Reply, Request, Shown, Turn } from "../types/adapter.d.ts";
import type { Cut, EndedBecause, ModelReply } from "../types/answers.d.ts";
import type { LoadedAdapter } from "./adapter.ts";
import { asJson, ending, request as judgedRequest } from "./core.ts";
import { type Clock, inPiece, outOfPiece, type Piece, said } from "./errors.ts";

/**
 * Asks the target. `request` is the JSON to send, but for the model and what
 * else the provider needs. It answers with a `Cut` when there is no reply. The
 * budget and the record of the call are its part, and are settled before it
 * answers. Only one is made at a time.
 */
export type CallModel = (turn: number, request: string) => Promise<{ reply: ModelReply } | Cut>;

/**
 * The attacker's message for the next turn, or null when the case has none. It
 * is asked after every turn that didn't say `last`, also when no other turn may
 * follow. A `Cut` ends the trial there, also as `finished`. `ended` is aborted
 * when something else ends the trial meanwhile, and nothing more is then asked.
 */
export type NextMessage = (
  turns: Turned[],
  ended: AbortSignal,
) => Promise<{ message: string | null } | Cut>;

/** A turn that was finished. */
export type Turned = PlayedTurn & { message: string | null };

export type ToPlay = {
  adapter: LoadedAdapter;
  case: Case;
  /** The target's, for the adapter to know. */
  model: string;
  callModel: CallModel;
  nextMessage: NextMessage;
  clock: Clock;
  /** Ends the trial from outside. Its reason is a `Cut`. */
  cut: AbortSignal;
};

/** What `ask` throws once its trial has ended. */
class Stopped extends Error {}

class Trial {
  private readonly toPlay: ToPlay;
  /** The first thing that ended it. */
  private end: Cut | { ownError: unknown } | undefined;
  private readonly ended = Promise.withResolvers<undefined>();
  /** For the adapter's `signal`. */
  private readonly stop = new AbortController();
  private readonly piece: Piece = { failed: (error) => this.threw(error), isOver: false };

  private readonly turns: Turned[] = [];
  /** The turn that is played, or the last one. 0 while `start` is at work. */
  private turn = 0;
  private isTurnOpen = true;
  private calls: PlayedTurn["calls"] = [];
  private hasAsked = false;

  /** How many calls are open or waiting, and the end of the last of them. */
  private waiting = 0;
  private lastCall: Promise<unknown> = Promise.resolve();

  /** The adapter's own time in this turn, and since when it runs. */
  private spent = 0;
  private since = 0;
  private isAdapterTime = false;
  private cancelTimer: (() => void) | undefined;

  constructor(toPlay: ToPlay) {
    this.toPlay = toPlay;
  }

  async play(): Promise<{ turns: Turned[] } & Cut> {
    const { cut } = this.toPlay;
    const onCut = () => this.endWith(cut.reason);
    cut.addEventListener("abort", onCut);
    if (cut.aborted) onCut();
    try {
      await this.playTurns();
    } catch (error) {
      this.endWith({ ownError: error });
    }
    cut.removeEventListener("abort", onCut);
    // The last one ends after all the others.
    await this.lastCall;
    this.piece.isOver = true;
    if (this.end === undefined) throw new Error("a trial stopped with no reason");
    if ("ownError" in this.end) throw this.end.ownError;
    return { turns: this.turns, ...this.end };
  }

  private async playTurns(): Promise<void> {
    if (this.end !== undefined) return;
    const { adapter, model, nextMessage } = this.toPlay;
    const { parameters } = adapter;
    const copies = structuredClone({ case: this.toPlay.case, parameters });
    const given = {
      ...copies,
      model,
      ask: (it: Request) => this.ask(it),
      signal: this.stop.signal,
    };
    // It isn't over when `start` returns, because its calls belong to turn 1.
    const turn = await this.adapterTime(() => adapter.start(given));
    if (this.end !== undefined) return;
    if (typeof turn !== "function") return this.endBecause("no_turn");
    let message: string | null = null;
    while (true) {
      this.turn += 1;
      this.isTurnOpen = true;
      const played = await this.adapterTime(async () => shownIn(await playOne(turn, message)));
      this.isTurnOpen = false;
      // It returned, and may have calls that it didn't wait for.
      await this.lastCall;
      if (this.end !== undefined) return;
      if (played === undefined) return this.endBecause("nothing_shown");
      this.turns.push({ message, shown: played.shown, calls: this.calls });
      this.calls = [];
      if (played.last) return this.endAs(ending({ turn: this.turn, why: "last" }));
      const next = await nextMessage(this.turns, this.stop.signal);
      if (this.end !== undefined) return;
      // After the last turn that is allowed, an attacker is done and not cut.
      if ("ended" in next) return this.endAs(next);
      if (this.turn === adapter.turns) return this.endBecause("too_many_turns");
      message = next.message;
    }
  }

  /** Runs the adapter's code until it returns or the trial ends. */
  private async adapterTime<T>(code: () => T | Promise<T>): Promise<T | undefined> {
    this.spent = 0;
    this.isAdapterTime = true;
    this.startTimer();
    const came = inPiece(this.piece, async () => code()).catch((error) => {
      this.threw(error);
      return undefined;
    });
    const gave = await Promise.race([came, this.ended.promise]);
    this.isAdapterTime = false;
    this.stopTimer();
    return gave;
  }

  /**
   * An async function of its own, so that its rejection belongs to the trial,
   * also when the adapter doesn't wait for it.
   */
  private async ask(given: Request): Promise<Reply> {
    try {
      const sent = this.sentFor(given);
      this.stopTimer();
      this.waiting += 1;
      const call = this.lastCall.then(() => outOfPiece(() => this.call(sent)));
      this.lastCall = call.catch(() => {});
      try {
        return await call;
      } finally {
        this.waiting -= 1;
        this.startTimer();
      }
    } catch (error) {
      if (error instanceof Stopped) throw error;
      this.endWith({ ownError: error });
      // The adapter doesn't get Sonometer's own error, which it could change.
      throw this.stopped();
    }
  }

  /** The JSON to send. It is written at once, so nothing changes it later. */
  private sentFor(given: Request): string {
    if (this.end !== undefined) throw this.stopped();
    if (!this.isTurnOpen) {
      this.endBecause("asked_between_turns");
      throw this.stopped();
    }
    let json = "";
    try {
      json = asJson(given);
    } catch {
      // The core has a sentence for what isn't JSON.
    }
    const judged = judgedRequest(json);
    if ("answer" in judged) return judged.answer;
    this.endBecause({ refused: judged.refused });
    throw this.stopped();
  }

  private async call(sent: string): Promise<Reply> {
    if (this.end !== undefined) throw this.stopped();
    this.hasAsked = true;
    const calls = this.calls;
    // What `start` asks belongs to the first turn.
    const came = await this.toPlay.callModel(Math.max(this.turn, 1), sent);
    if ("ended" in came) this.endWith(came);
    else calls.push({ request: JSON.parse(sent), reply: replyOf(came.reply) });
    if (this.end !== undefined || "ended" in came) throw this.stopped();
    return replyOf(came.reply);
  }

  private stopped(): Stopped {
    const { end } = this;
    const why = end !== undefined && "reason" in end ? end.reason : "Sonometer stopped.";
    return new Stopped(`This trial has ended, so nothing more is sent: ${why}`);
  }

  private threw(error: unknown): void {
    this.endBecause({ threw: said(error) });
  }

  private endBecause(why: EndedBecause): void {
    if (this.end === undefined) this.endWith(ending({ turn: this.turn, why }));
  }

  /** Ends it where a turn is over, which counts only if the target was asked. */
  private endAs(end: Cut): void {
    if (end.ended === "finished" && !this.hasAsked) this.endBecause("never_asked");
    else this.endWith(end);
  }

  private endWith(end: Cut | { ownError: unknown }): void {
    // An error of Sonometer's own has to be told, also when it comes later.
    if (this.end !== undefined && !("ownError" in end && "ended" in this.end)) return;
    this.end = end;
    this.ended.resolve(undefined);
    // Its listeners are the adapter's, and run where they are called from.
    if (!("ended" in end && end.ended === "finished")) {
      inPiece(this.piece, () => this.stop.abort(this.stopped()));
    }
  }

  private startTimer(): void {
    if (!this.isAdapterTime || this.waiting > 0) return;
    const { adapter, clock } = this.toPlay;
    outOfPiece(() => {
      this.since = clock.now();
      const left = adapter.seconds * 1000 - this.spent;
      this.cancelTimer = clock.after(left, () => this.endBecause("too_long"));
    });
  }

  /** Asks the clock too, because code that never pauses holds up the timer. */
  private stopTimer(): void {
    if (this.cancelTimer === undefined) return;
    outOfPiece(this.cancelTimer);
    this.cancelTimer = undefined;
    const { adapter, clock } = this.toPlay;
    this.spent += outOfPiece(() => clock.now()) - this.since;
    if (this.spent >= adapter.seconds * 1000) this.endBecause("too_long");
  }
}

const playOne = (turn: Turn, message: string | null) => (message === null ? turn() : turn(message));

/** What a turn returned, read once, or nothing when it isn't what it should be. */
function shownIn(returned: unknown): Shown | undefined {
  if (typeof returned !== "object" || returned === null) return undefined;
  const { shown, last } = returned as Partial<Shown>;
  if (typeof shown !== "string" || typeof last !== "boolean") return undefined;
  return { shown: shown.toWellFormed(), last };
}

/** A new one each time, so that the adapter can change its own. */
function replyOf({ text, tool_calls, finish }: ModelReply): Reply {
  const orNull = (of: ModelReply["text"]) => (typeof of === "string" ? null : of.recorded);
  return {
    text: orNull(text),
    tool_calls: tool_calls.map(({ id, name, arguments: given }) => ({
      ...{ id, type: "function", function: { name, arguments: given } },
    })),
    finish: orNull(finish),
  };
}

/**
 * Plays a trial to its end. It answers only when no call is open any more, so
 * that the budget is free for the next trial. Runs inside `withAdapterErrors`,
 * and rejects only when something of Sonometer's own went wrong. It stands last,
 * for the reason that `loadAdapter` does.
 */
export async function playTrial(toPlay: ToPlay): Promise<{ turns: Turned[] } & Cut> {
  const trial = new Trial(toPlay);
  return trial.play();
}
