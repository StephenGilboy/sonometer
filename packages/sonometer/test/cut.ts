// Test help: a built file, cut as an install that broke off may leave it.
import assert from "node:assert/strict";
import { cpSync, readFileSync, symlinkSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { temporaryFolder, write } from "./repository.ts";

/** A copy of the package as it is built, in a folder of its own. */
export function built(t: Parameters<typeof temporaryFolder>[0]): string {
  const folder = temporaryFolder(t);
  const own = join(import.meta.dirname, "..");
  for (const part of ["package.json", "dist", "wasm"]) {
    cpSync(join(own, part), join(folder, part), { recursive: true });
  }
  symlinkSync(join(own, "node_modules"), join(folder, "node_modules"));
  return folder;
}

/** Where each statement of a file starts, but for the first. */
export function endsOf(text: string): number[] {
  const ends = [...text.matchAll(/(?<=\n)(?=[^\s}])/g)].map(({ index }) => index);
  assert.ok(ends.length > 1);
  return ends;
}

type Module = { [name: string]: unknown };

/** What loads of the file when it is cut after each statement, and of the whole one. */
export async function cuts(
  t: Parameters<typeof temporaryFolder>[0],
  name: string,
): Promise<{ cut: Module[]; whole: Module }> {
  const folder = built(t);
  const text = readFileSync(join(folder, `dist/${name}.js`), "utf8");
  const load = async (end: number): Promise<Module> => {
    // A name of its own, since Node keeps what it has loaded.
    const file = `dist/${name}-cut-${end}.js`;
    write(folder, { [file]: text.slice(0, end) });
    return import(pathToFileURL(join(folder, file)).href);
  };
  const ends = endsOf(text);
  // One that Node can't read has nothing either.
  const cut = await Promise.all(ends.map((end) => load(end).catch(() => ({}))));
  return { cut, whole: await load(text.length) };
}
