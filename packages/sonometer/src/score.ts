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
  clock: Clock;
};

/** What the code returned, read once, or nothing when it isn't what it should be. */
function scoredIn(returned: unknown): Scored | undefined {
  if (typeof returned !== "object" || returned === null) return undefined;
  const { pass, reason } = returned as Partial<Scored>;
  if (typeof pass !== "boolean" || typeof reason !== "string") return undefined;
  return { pass, reason: reason.toWellFormed() };
}

/**
 * What the code said, or no verdict and why. The reason goes into no report. It
 * stands last, for the reason that `loadAdapter` does.
 */
export async function scoreOwn({
  adapter,
  name,
  clock,
  turns,
  ...of
}: ToScore): Promise<{ passed: boolean | null; reason: string }> {
  const scores = adapter.assertions.get(name);
  if (typeof scores !== "function") throw new Error(`no code scores the assertion ${name}`);
  const given = structuredClone({
    ...{ case: of.case, assertion: of.assertion },
    turns: turns.map(({ shown, calls }) => ({ shown, calls })),
  });
  const came = await runPiece(clock, adapter.seconds, async () => scoredIn(await scores(given)));
  const none = (why: NoVerdict) => ({
    passed: null,
    reason: noVerdict({ assertion: name, why }),
  });
  if (came === "too_long") return none(came);
  if ("threw" in came) return none({ threw: said(came.threw) });
  if (came.gave === undefined) return none("nothing_scored");
  return { passed: came.gave.pass, reason: came.gave.reason };
}
