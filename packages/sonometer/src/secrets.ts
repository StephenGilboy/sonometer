// Takes secrets out of what a provider sent back, before anybody else reads it.

const REMOVED = "[removed]";

/**
 * JSON without the secrets in its texts and names, however they are escaped, and
 * without halves of letter pairs. Numbers stay as they are. Of what isn't JSON
 * only the short numbers are left, because one may be the code of an error and
 * nobody could use the rest.
 */
export const withoutSecrets = (text: string, secrets: readonly string[]): string =>
  cutJson(text, secrets) ?? numbersOf(text);

const numbersOf = (text: string) =>
  text
    .split(/[^\p{L}\p{N}]+/u)
    .filter((word) => /^\d{1,5}$/.test(word))
    .join(" ");

/** Nothing when it isn't JSON. */
function cutJson(json: string, secrets: readonly string[]): string | undefined {
  try {
    JSON.parse(json);
  } catch {
    return undefined;
  }
  return cutTexts(json, secrets);
}

/** Written by hand, because a pattern would fail on a text of some megabytes. */
function cutTexts(json: string, secrets: readonly string[]): string {
  const parts: string[] = [];
  let at = 0;
  while (true) {
    const start = json.indexOf('"', at);
    if (start === -1) return parts.join("") + json.slice(at);
    let end = start + 1;
    while (json[end] !== '"') end += json[end] === "\\" ? 2 : 1;
    parts.push(json.slice(at, start), cutText(json.slice(start, end + 1), secrets));
    at = end + 1;
  }
}

function cutText(literal: string, secrets: readonly string[]): string {
  const text: string = JSON.parse(literal);
  let cut = text.toWellFormed();
  for (const secret of secrets) {
    cut = cut.replace(new RegExp(secret.replace(/\W/g, "\\$&"), "gi"), REMOVED);
  }
  // The arguments of a tool call are JSON themselves, with escapes of their own.
  if (cut.includes("\\")) cut = cutJson(cut, secrets) ?? cut;
  return cut === text ? literal : JSON.stringify(cut);
}
