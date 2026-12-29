// The hashes of the files that a run is made from, which show later whether one
// of them has changed. Nothing here runs a file.
import { readFileSync } from "node:fs";
import type { ListedPlace } from "../types/answers.d.ts";
import { fileHash, type Hashes } from "./core.ts";
import { find } from "./places.ts";

/** The core has it that both of these separate folders. */
export const names = (path: string) => path.split(/[\\/]/);

export function hashed(file: string): string | undefined {
  let content: Buffer;
  try {
    content = readFileSync(file);
  } catch {
    return undefined;
  }
  return fileHash(content);
}

/** A file by its path from the root, which is never read outside of it. */
export function listedFile(root: string, path: string): { place: ListedPlace; hash?: string } {
  const place = find(root, names(path));
  if (place === "missing") return { place };
  if ("blocked" in place) {
    return { place: place.blocked === "leads_outside" ? "leads_outside" : "cannot_read" };
  }
  // Reading from a pipe would wait for ever.
  const hash = place.stats.isFile() ? hashed(place.at) : undefined;
  return hash === undefined ? { place: "cannot_read" } : { place: "read", hash };
}

/** The hash of each of these files that can be read. */
export const hashesOf = (root: string, paths: string[]): Hashes =>
  Object.fromEntries(
    paths.flatMap((path) => {
      const { hash } = listedFile(root, path);
      return hash === undefined ? [] : [[path, hash]];
    }),
  );
