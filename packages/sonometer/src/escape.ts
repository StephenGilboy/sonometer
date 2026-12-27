/** Control characters, line breaks and what turns the direction of text. */
const UNSAFE = /[\p{Cc}\p{Zl}\p{Zp}\p{Bidi_Control}]/gu;

const hex = (character: string) => character.codePointAt(0)?.toString(16) ?? "";

/**
 * Text from a file or an argument, safe to print on one line: what is unsafe
 * is written as `\u{1b}`.
 */
export const escaped = (text: string): string =>
  text.replace(UNSAFE, (character) => `\\u{${hex(character)}}`);

/**
 * JSON text on one line, safe to print. `JSON.stringify` leaves some of what
 * is unsafe as it is, always inside a text, where `\u009b` means the same.
 */
export const json = (value: unknown): string =>
  JSON.stringify(value).replace(UNSAFE, (character) => `\\u${hex(character).padStart(4, "0")}`);
