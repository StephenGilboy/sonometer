import { parseArgs } from "node:util";
import { escaped } from "./escape.ts";

/** What a command was asked: every command takes --json, and some take numbers. */
export type Arguments<Name extends string> = { json: boolean } & { [name in Name]?: number };

/**
 * The arguments of a command, or the sentence that says what is wrong.
 * `numbers` has each argument that takes a number, with one to show as an
 * example. A command that prints no JSON doesn't take `--json`.
 */
export function readArguments<Name extends string>(
  command: string,
  args: string[],
  numbers: Record<Name, number>,
  hasJson = true,
): Arguments<Name> | string {
  const names = Object.keys(numbers);
  const unknown = (arg: string) => {
    const known = [...names, ...(hasJson ? ["json"] : [])].map((name) => `--${name}`);
    const list = known.length === 0 ? "" : `${known.join(", ")} and `;
    return `sonometer ${command} doesn't know "${escaped(arg)}", only ${list}--help.`;
  };
  const isNumber = (name: string): name is Name => Object.hasOwn(numbers, name);
  const { tokens } = parseArgs({
    args,
    options: {
      ...Object.fromEntries(names.map((name) => [name, { type: "string" } as const])),
      json: { type: "boolean" },
    },
    // Then it reports everything it was given, and judges nothing.
    strict: false,
    allowPositionals: true,
    tokens: true,
  });
  const found: { [name in Name]?: number } = {};
  const seen = new Set<string>();
  for (const token of tokens) {
    if (token.kind === "option-terminator") return unknown("--");
    if (token.kind === "positional") return unknown(token.value);
    const { name, rawName, value } = token;
    // Without a value, `cli.ts` has answered it.
    if (name === "help") return "--help takes no value.";
    // As it was typed: `-cases` is read as five arguments, the first being `-c`.
    if (!(name === "json" && hasJson) && !isNumber(name)) {
      return unknown((args[token.index] ?? rawName).replace(/=.*/s, ""));
    }
    if (seen.has(name)) return `${rawName} is given more than once.`;
    seen.add(name);
    if (name === "json") {
      if (value !== undefined) return "--json takes no value.";
      continue;
    }
    const number = decimal(value);
    if (number === undefined) return `${rawName} needs a number, such as ${numbers[name]}.`;
    found[name] = number;
  }
  return { ...found, json: seen.has("json") };
}

/** Whether the text is a number is settled here. Whether it makes sense isn't. */
function decimal(text = ""): number | undefined {
  const number = /^[+-]?(\d+\.?\d*|\.\d+)(e[+-]?\d+)?$/i.test(text) ? Number(text) : Infinity;
  return Number.isFinite(number) ? number : undefined;
}
