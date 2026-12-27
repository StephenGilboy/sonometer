// The terms test: no words that GLOSSARY.md has replaced. The words are read
// from its table, so a new one there is covered at once. The core's tests have
// the same in Rust.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";

const glossary = readFileSync(join(import.meta.dirname, "../../../GLOSSARY.md"), "utf8");

const replaced = (glossary.split("## Words not to use")[1] ?? "")
  .split("\n")
  .flatMap((line) => /^\| (?!Don't say|-)(.+?) \|/.exec(line)?.[1] ?? []);

const words = (text: string) => text.toLowerCase().match(/[\p{L}\p{N}]+/gu) ?? [];

/** The replaced words a text holds: whole words, in any case or in the plural. */
export function replacedWords(text: string): string[] {
  const spaced = ` ${words(text).join(" ")} `;
  return replaced.filter((term) => {
    const one = words(term).join(" ");
    const forms = [one, `${one}s`, `${one}es`, one.replace(/criterion$/, "criteria")];
    return forms.some((form) => spaced.includes(` ${form} `));
  });
}

export const assertPlain = (text: string) => assert.deepEqual(replacedWords(text), [], text);
