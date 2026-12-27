/**
 * Text from a file or an argument, safe to print on one line: control
 * characters, line breaks and what turns the direction of text are written
 * as `\u{1b}`.
 */
export const escaped = (text: string): string =>
  text.replace(
    /[\p{Cc}\p{Zl}\p{Zp}\p{Bidi_Control}]/gu,
    (character) => `\\u{${character.codePointAt(0)?.toString(16)}}`,
  );
