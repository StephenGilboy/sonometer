// Asks git about the repository, and changes nothing in it.
import { spawnSync } from "node:child_process";
import type { Commit, Recorded } from "../types/answers.d.ts";

/** What git said, or nothing when it couldn't be asked. */
export function git(root: string, args: string[]): { status: number; stdout: string } | undefined {
  try {
    const { status, stdout } = spawnSync("git", args, {
      ...{ cwd: root, encoding: "utf8", timeout: 60_000, windowsHide: true },
      // What it prints on standard error isn't for whoever runs Sonometer.
      stdio: ["ignore", "pipe", "ignore"],
    });
    // Without a status it wasn't started, or was stopped.
    return status === null ? undefined : { status, stdout };
  } catch {
    // Node may not be allowed to start anything.
    return undefined;
  }
}

/** The commit that is checked out, and whether anything isn't in it. */
export function commitOf(root: string): Recorded<Commit> {
  const head = git(root, ["rev-parse", "--verify", "--quiet", "HEAD"]);
  const id = head?.stdout.trim() ?? "";
  if (!/^[0-9a-f]{40,64}$/.test(id)) return "not recorded";
  // Without the option, it may write down what it found, for the next time.
  const changes = git(root, ["--no-optional-locks", "status", "--porcelain"]);
  const uncommitted: Recorded<boolean> =
    changes?.status === 0 ? { recorded: changes.stdout !== "" } : "not recorded";
  return { recorded: { id, uncommitted } };
}
