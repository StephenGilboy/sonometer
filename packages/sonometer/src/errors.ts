// Whose error it is. An adapter's code runs in the same process, and an error
// that it leaves uncaught, such as one in a timer, would end that process.
import { AsyncLocalStorage } from "node:async_hooks";
import { setImmediate } from "node:timers/promises";

/** The time as Sonometer sees it, so that a test can move it by hand. */
export type Clock = {
  /** In milliseconds, from any moment on. */
  now(): number;
  /** Calls `then` once this time is over. What it returns cancels that. */
  after(milliseconds: number, then: () => void): () => void;
};

/** One piece of an adapter's work, such as loading it or one trial. */
export type Piece = { failed: (error: unknown) => void; isOver: boolean };

const pieces = new AsyncLocalStorage<Piece>();

/** Runs an adapter's code, so that its errors are known for those of `piece`. */
export const inPiece = <T>(piece: Piece, code: () => T): T => pieces.run(piece, code);

/** Runs Sonometer's own code, when an adapter's called it. */
export const outOfPiece = <T>(code: () => T): T => pieces.exit(code);

/**
 * Runs `work`, in which adapters are loaded and played. An uncaught error of a
 * piece that is still open goes to that piece, and one of a piece that is over
 * to `late`. Any other is Sonometer's own: it aborts `stop`, and this rejects
 * with it once `work` has ended.
 */
export async function withAdapterErrors<T>(
  late: (error: unknown) => void,
  work: (stop: AbortSignal) => Promise<T>,
): Promise<T> {
  const stop = new AbortController();
  const uncaught = (error: unknown) => {
    const piece = pieces.getStore();
    if (piece === undefined) stop.abort(new Own(error));
    else if (piece.isOver) late(error);
    else piece.failed(error);
  };
  process.on("uncaughtException", uncaught);
  process.on("unhandledRejection", uncaught);
  const [ended] = await Promise.allSettled([work(stop.signal)]);
  // Node tells of a rejection only after everything that is ready has run.
  await setImmediate();
  process.off("uncaughtException", uncaught);
  process.off("unhandledRejection", uncaught);
  if (stop.signal.reason instanceof Own) throw stop.signal.reason.error;
  if (ended.status === "rejected") throw ended.reason;
  return ended.value;
}

/** The error of `stop`, which may be `undefined` or anything else. */
class Own {
  error: unknown;
  constructor(error: unknown) {
    this.error = error;
  }
}

/** What one piece of an adapter's work came to. */
export type Came<T> = { gave: T } | { threw: unknown } | "too_long";

/** Runs one piece that asks the target nothing. The first thing that it comes to counts. */
export function runPiece<T>(
  clock: Clock,
  seconds: number,
  code: () => T | Promise<T>,
): Promise<Came<Awaited<T>>> {
  return new Promise((resolve) => {
    const end = (came: Came<Awaited<T>>) => {
      piece.isOver = true;
      cancel();
      resolve(came);
    };
    const start = clock.now();
    // Code that never pauses holds up the timer.
    const isLate = () => clock.now() - start >= seconds * 1000;
    const piece: Piece = { failed: (error) => end({ threw: error }), isOver: false };
    const cancel = clock.after(seconds * 1000, () => end("too_long"));
    inPiece(piece, async () => code()).then(
      (gave) => end(isLate() ? "too_long" : { gave: gave as Awaited<T> }),
      (error) => end({ threw: error }),
    );
  });
}

/** An error as a text. Anything can be thrown, also what can't be written as one. */
export function said(error: unknown): string {
  try {
    return String(error);
  } catch {
    return "something that can't be written as text";
  }
}
