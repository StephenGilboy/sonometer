// Takes secrets out of what a provider sent back, before anybody else reads it.

const REMOVED = "[removed]";

/**
 * JSON without the secrets in its texts and names, however they are escaped, and
 * without halves of letter pairs. Numbers stay as they are. Of what isn't JSON
 * only the short numbers are left, because one may be the code of an error and
 * nobody could use the rest. One that is written as a code still reads as one.
 */
export function withoutSecrets(text: string, secrets: readonly string[]): string {
  // Once for each answer, because one can have a million texts.
  const patterns = secrets.map(patternOf);
  try {
    JSON.parse(text);
  } catch {
    return numbersOf(cutOut(text, patterns));
  }
  return cutTexts(text, patterns);
}

/** An escaped line break would hide the number after it. */
const numbersOf = (text: string) => {
  const plain = text
    .replace(/\\u([0-9a-f]{4})/gi, (_, code) => String.fromCharCode(Number.parseInt(code, 16)))
    .replace(/\\[nrt]/g, " ");
  const numbers = plain.matchAll(/(Error: )?(?<![\p{L}\p{N}])(\d{1,5})(?![\p{L}\p{N}])(:)?/gu);
  return [...numbers].map(([, name = "", number, colon = ""]) => name + number + colon).join(" ");
};

/**
 * Each sign of a secret may stand as itself or escaped, also more than
 * once, such as in the arguments of a tool call, which are JSON inside JSON.
 */
function patternOf(secret: string): RegExp {
  const signOf = (sign: string) => {
    const code = sign.charCodeAt(0).toString(16).padStart(2, "0");
    return `\\\\{0,8}(?:\\x${code}|u00${code})`;
  };
  return new RegExp([...secret].map(signOf).join(""), "gi");
}

const cutOut = (text: string, patterns: readonly RegExp[]): string =>
  patterns.reduce((cut, pattern) => cut.replace(pattern, REMOVED), text);

/** Written by hand, because a pattern would fail on a text of some megabytes. */
function cutTexts(json: string, patterns: readonly RegExp[]): string {
  const parts: string[] = [];
  let at = 0;
  while (true) {
    const start = json.indexOf('"', at);
    if (start === -1) return parts.join("") + json.slice(at);
    let end = start + 1;
    while (json[end] !== '"') end += json[end] === "\\" ? 2 : 1;
    parts.push(json.slice(at, start), cutText(json.slice(start, end + 1), patterns));
    at = end + 1;
  }
}

function cutText(literal: string, patterns: readonly RegExp[]): string {
  const text: string = JSON.parse(literal);
  const cut = cutOut(text.toWellFormed(), patterns);
  return cut === text ? literal : JSON.stringify(cut);
}
