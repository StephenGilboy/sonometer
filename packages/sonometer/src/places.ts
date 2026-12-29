// Finds a path in the repository, without ever going outside it.
import { lstatSync, realpathSync, type Stats } from "node:fs";
import { isAbsolute, join, relative, sep } from "node:path";
import type { Blocked } from "../types/answers.d.ts";
import { isOurs } from "./stopped.ts";

/** What is at a path. `at` is where it really is, with every link followed. */
export type Place = "missing" | { blocked: Blocked } | { at: string; stats: Stats };

/**
 * Walks from the repository's root to the last name, one at a time, and stops
 * at the first step that leaves the repository. `root` is itself a real path.
 */
export function find(root: string, names: string[]): Place {
  let at = root;
  try {
    let stats = lstatSync(at);
    for (const name of names) {
      if (!stats.isDirectory()) return "missing";
      at = join(at, name);
      if (!isInside(root, at)) return { blocked: "leads_outside" };
      stats = lstatSync(at);
      if (!stats.isSymbolicLink()) continue;
      const target = follow(at);
      // It is there and leads nowhere, which is not the same as missing.
      if (target === undefined) return { blocked: "cannot_open" };
      if (!isInside(root, target)) return { blocked: "leads_outside" };
      at = target;
      stats = lstatSync(at);
    }
    return { at, stats };
  } catch (error) {
    if (isOurs(error)) throw error;
    return isMissing(error) ? "missing" : { blocked: "cannot_open" };
  }
}

function follow(link: string): string | undefined {
  try {
    return realpathSync(link);
  } catch {
    return undefined;
  }
}

const isMissing = (error: unknown) =>
  error instanceof Error && "code" in error && error.code === "ENOENT";

function isInside(root: string, path: string): boolean {
  const way = relative(root, path);
  // It is absolute when the two are on different drives of Windows.
  return way !== ".." && !way.startsWith(`..${sep}`) && !isAbsolute(way);
}
