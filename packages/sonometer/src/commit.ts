// Asks git about the repository, and changes nothing in it.
import { spawnSync } from "node:child_process";
import type { Commit, Recorded } from "../types/answers.d.ts";

/**
 * With one of these, git answers about another repository than the one that it
 * is asked in. A git hook sets some of them.
 */
const OF_ANOTHER = [
  ...["GIT_DIR", "GIT_COMMON_DIR", "GIT_WORK_TREE", "GIT_PREFIX", "GIT_INDEX_FILE"],
  ...["GIT_OBJECT_DIRECTORY", "GIT_ALTERNATE_OBJECT_DIRECTORIES", "GIT_SHALLOW_FILE"],
];

function environment(): NodeJS.ProcessEnv {
  const all = Object.entries(process.env);
  return Object.fromEntries(all.filter(([name]) => !OF_ANOTHER.includes(name.toUpperCase())));
}

/** What git said, or nothing when it couldn't be asked. */
export function git(root: string, args: string[]): { status: number; stdout: string } | undefined {
  try {
    const { status, stdout } = spawnSync("git", args, {
      ...{ cwd: root, encoding: "utf8", timeout: 60_000, windowsHide: true },
      // A line for each of very many new files.
      maxBuffer: 1024 ** 3,
      // What it prints on standard error isn't for whoever runs Sonometer.
      stdio: ["ignore", "pipe", "ignore"],
      env: environment(),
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
  // Without the first option, it may write down what it found, for the next
  // time. The last two are for whoever set git up to leave something out.
  const all = ["--untracked-files=normal", "--ignore-submodules=none"];
  const changes = git(root, ["--no-optional-locks", "status", "--porcelain", ...all]);
  const uncommitted: Recorded<boolean> =
    changes?.status === 0 ? { recorded: changes.stdout !== "" } : "not recorded";
  return { recorded: { id, uncommitted } };
}
