import type { Reading } from "../types/answers.d.ts";
import type { Outcome } from "./command.ts";
import { escaped } from "./escape.ts";

/** The exit code when there is no answer. No answer of a command has it. */
export const NO_ANSWER = 3;

/**
 * Whether an error is a mistake of Sonometer's own, whatever was being read. A
 * name that nothing has is one. A file cut short between two functions still
 * loads, and the missing function is only noticed when it is called.
 */
export const isOurs = (error: unknown): boolean => error instanceof ReferenceError;

/** What to say when a file of Sonometer itself is missing or broken. */
export function notLoaded(error: unknown): string {
  // Node puts the files that asked for a missing one in lines of their own.
  const [what = ""] = (error instanceof Error ? error.message : String(error)).split("\n");
  return `Sonometer can't load its own files: ${escaped(what)}. Install Sonometer again.\n`;
}

/** A file that the core was given, with about as many bytes. */
export type Sized = { path: string; size: number };

type Largest = Sized & { isOfRun: boolean };

/** The largest file that the core was given. `records` are the largest of a run. */
export function largest({ files }: Reading, records?: Sized): Largest | undefined {
  const sizes = Object.entries(files).flatMap(([path, file]): Largest[] =>
    typeof file === "object" && "text" in file
      ? [{ path, size: file.text.length, isOfRun: false }]
      : [],
  );
  if (records !== undefined) sizes.push({ ...records, isOfRun: true });
  return sizes.sort((one, other) => other.size - one.size)[0];
}

/** What the core stopped with, and what can be done. */
export function why(error: unknown, largest?: Largest): string {
  return `${escaped(String(error)).replace(/\.$/, "")}.${advice(error, largest)}`;
}

function advice(error: unknown, largest?: Largest): string {
  // What WebAssembly throws, and a text too long for JavaScript.
  const isSize = error instanceof Error && /^R(untime|ange)Error$/.test(error.name);
  if (!isSize) return " This is a mistake in Sonometer, not in your files.";
  if (largest === undefined) {
    return " A very large file can cause this. If there is none, this is a mistake in Sonometer.";
  }
  const path = `\`${escaped(largest.path)}\``;
  return largest.isOfRun
    ? ` Very large records of a run can cause this. The largest here are ${path}. Once that run's folder is moved out of the results folder, the others can be read.`
    : ` A very large case file or validation set can cause this. The largest one here is ${path}. Make it smaller, or split it between evals.`;
}

/**
 * What to say when something threw. `largest` is the largest file that the
 * core was given, which matters when it ran out of memory.
 */
export function stopped(error: unknown, largest?: Largest): Outcome {
  // The reader has an answer for every file, so only the folder itself is left.
  if (error instanceof Error && "syscall" in error) {
    const why = escaped(error.message);
    return {
      stderr: `Sonometer can't read the folder it was run in: ${why}. Run it in a folder that is there and that you may open.\n`,
      exitCode: NO_ANSWER,
    };
  }
  return {
    stderr: `Sonometer stopped before it had an answer: ${why(error, largest)}\n`,
    exitCode: NO_ANSWER,
  };
}
