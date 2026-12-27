import type { Outcome } from "./command.ts";
import { escaped } from "./escape.ts";

/** The exit code when there is no answer. No answer of a command has it. */
export const NO_ANSWER = 3;

/**
 * What to say when something threw. `largest` is the largest file that the
 * core was given, which matters when it ran out of memory.
 */
export function stopped(error: unknown, largest?: string): Outcome {
  // The reader has an answer for every file, so only the folder itself is left.
  if (error instanceof Error && "syscall" in error) {
    const why = escaped(error.message);
    return {
      stderr: `Sonometer can't read the folder it was run in: ${why}. Run it in a folder that is there and that you may open.\n`,
      exitCode: NO_ANSWER,
    };
  }
  // What WebAssembly throws, and a text too long for JavaScript.
  const isSize = error instanceof Error && /^R(untime|ange)Error$/.test(error.name);
  const size =
    largest !== undefined
      ? ` A very large case file or validation set can cause this. The largest one here is \`${escaped(largest)}\`. Make it smaller, or split it between evals.`
      : " A very large file can cause this. If there is none, this is a mistake in Sonometer.";
  const advice = isSize ? size : " This is a mistake in Sonometer, not in your files.";
  const what = escaped(String(error)).replace(/\.$/, "");
  return {
    stderr: `Sonometer stopped before it had an answer: ${what}.${advice}\n`,
    exitCode: NO_ANSWER,
  };
}
