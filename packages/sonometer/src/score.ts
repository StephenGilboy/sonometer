// Has the adapter score an assertion that the repository holds itself.
import type { Case, Scored } from "../types/adapter.d.ts";
import type { NoVerdict } from "../types/answers.d.ts";
import type { LoadedAdapter } from "./adapter.ts";
import { noVerdict } from "./core.ts";
import { type Clock, runPiece, said } from "./errors.ts";
import type { Turned } from "./play.ts";

export type ToScore = {
  adapter: LoadedAdapter;
  /** The assertion's name. The adapter has a function for it. */
  name: string;
  case: Case;
  /** What the case itself says of this assertion. */
  assertion: { [field: string]: unknown };
  turns: Turned[];
  /** Whether no other turn can follow. */
  last: boolean;
  clock: Clock;
};

/** A verdict, or none and why. */
export type FromCode = { passed: boolean | null; reason: string };

/** What the code returned, read once, or why it is no verdict. */
function scoredIn(returned: unknown): Scored | NoVerdict {
  if (returned === undefined) return "nothing";
  if (typeof returned !== "object" || returned === null) return "nothing_scored";
  const { pass, reason } = returned as Partial<Scored>;
  if (typeof pass !== "boolean" || typeof reason !== "string") return "nothing_scored";
  return { pass, reason: reason.toWellFormed() };
}

/**
 * What the code said, or no verdict and why. The reason goes into no report. It
 * stands last, for the reason that `loadAdapter` does.
 */
export async function scoreOwn({ adapter, name, clock, turns, ...of }: ToScore): Promise<FromCode> {
  const scores = adapter.assertions.get(name);
  if (typeof scores !== "function") throw new Error(`no code scores the assertion ${name}`);
  const given = structuredClone({
    ...{ case: of.case, assertion: of.assertion, last: of.last },
    turns: turns.map(({ shown, calls }) => ({ shown, calls })),
  });
  const came = await runPiece(clock, adapter.seconds, async () => scoredIn(await scores(given)));
  const none = (why: NoVerdict) => ({
    passed: null,
    reason: noVerdict({ assertion: name, why }),
  });
  if (came === "too_long") return none(came);
  if ("threw" in came) return none({ threw: said(came.threw) });
  if (typeof came.gave === "string" || !("pass" in came.gave)) return none(came.gave);
  return { passed: came.gave.pass, reason: came.gave.reason };
}
