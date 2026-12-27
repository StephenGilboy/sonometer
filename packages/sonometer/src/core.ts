// The way into Sonometer's rules, which are Rust compiled to WebAssembly.
// Answers cross as JSON text, and their types are generated from the Rust ones.
import type { CasesNeeded, PlannedIntervals, Reply } from "../types/answers.d.ts";
import { definition_format, plan_cases_needed, plan_intervals } from "../wasm/sonometer_wasm.js";

/** The definition format the core reads. */
export const definitionFormat = (): number => JSON.parse(definition_format());

/** Both confidence intervals. Without a rate, they are for when nothing fails. */
export const plannedIntervals = (
  cases: number,
  trials: number,
  rate?: number,
): Reply<PlannedIntervals> => JSON.parse(plan_intervals(cases, trials, rate));

/** The cases needed for a cases interval this many points wide or narrower. */
export const casesNeeded = (width: number): Reply<CasesNeeded> =>
  JSON.parse(plan_cases_needed(width));
