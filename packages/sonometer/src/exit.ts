// Notices when an adapter ends the process before Sonometer has answered.
// Without this, a script would take exit code 0 for a run that went well.
import { writeSync } from "node:fs";
import { escaped } from "./escape.ts";
import { NO_ANSWER } from "./stopped.ts";

/** How far the run was. The folder is there once something is recorded. */
export type Progress = { folder: string | undefined; hasEnded: boolean };

/**
 * Tells of every exit from now on, until what it returns is called. `progress`
 * is asked when it happens.
 */
export function noticeExit(progress: () => Progress): () => void {
  const notice = () => {
    process.exitCode = NO_ANSWER;
    const { folder, hasEnded } = progress();
    const before = hasEnded ? "its report was printed" : "the run was over";
    const recorded =
      folder === undefined
        ? "Nothing was recorded."
        : `What was recorded is in \`${escaped(folder)}\`.`;
    try {
      // Nothing that waits is printed any more.
      writeSync(
        2,
        `The adapter ended Sonometer before ${before}, such as with \`process.exit()\`. Take that out. ${recorded}\n`,
      );
    } catch {
      // The exit code still says it.
    }
  };
  process.on("exit", notice);
  // From then on Sonometer ends the process itself, and no listener of the
  // adapter's may change the exit code.
  return () => void process.removeAllListeners("exit");
}
