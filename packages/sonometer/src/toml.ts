/// <reference lib="esnext.temporal" />
// TOML as the core takes it: a table written as JSON. JSON has no dates and no
// `nan` or `inf`, so those become the text that TOML writes for them, as
// development/decisions/dates-cross-as-text.md says.
import { parse, TomlError } from "smol-toml";
import { isOurs } from "./stopped.ts";

/** A file's table as JSON, or the line of the mistake when that is known. */
export type Toml = { json: string } | { line: number | null };

export function readToml(text: string): Toml {
  try {
    const table = parse(text, {
      // The old dates turn 30 February into 2 March without a word.
      useLegacyDate: false,
      // Without this, a whole number that TOML allows can be a mistake.
      integersAsBigInt: "asNeeded",
    });
    return { json: JSON.stringify(table, asText) };
  } catch (error) {
    if (isOurs(error)) throw error;
    // Anything else, such as tables nested too deep to write, has no line.
    return { line: error instanceof TomlError ? error.line : null };
  }
}

/** Reads the value from `this`, because a date has already become a text. */
function asText(this: Record<string, unknown>, key: string): unknown {
  const value = this[key];
  // The core reads every number as this kind, so it loses nothing by it.
  if (typeof value === "bigint") return numberOrText(Number(value));
  if (typeof value === "number") return numberOrText(value);
  // With its time zone in brackets, a time would pass for somebody's name.
  if (value instanceof Temporal.ZonedDateTime) return value.toString({ timeZoneName: "never" });
  return isDateOrTime(value) ? value.toString() : value;
}

function numberOrText(value: number): number | string {
  if (Number.isNaN(value)) return "nan";
  if (Number.isFinite(value)) return value;
  return value > 0 ? "inf" : "-inf";
}

const isDateOrTime = (value: unknown) =>
  value instanceof Temporal.PlainDate ||
  value instanceof Temporal.PlainTime ||
  value instanceof Temporal.PlainDateTime;
