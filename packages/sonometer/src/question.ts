// What a person reads before a live run spends anything, and their answer. No
// flag, variable or file answers for them.
import { createInterface } from "node:readline";
import type { Readable } from "node:stream";
import type { Budget, Question } from "../types/answers.d.ts";
import { dollars } from "./commands/check.ts";
import { escaped } from "./escape.ts";

/** Such as `$2.00` or `100,000 tokens`. */
export const amountOf = ({ amount, unit }: Budget): string =>
  unit === "usd" ? dollars(amount) : `${amount.toLocaleString("en-US")} tokens`;

/** Every line that is shown, the last one being what to type. */
export function questionText(of: Question): string {
  const { models, trials, estimated_cost, budget, in_dollars, oldest_price } = of;
  const roles = Object.entries(models);
  const width = Math.max(...roles.map(([role]) => role.length));
  const estimate =
    estimated_cost === null
      ? "not known, because a price is missing or something in the definition that it goes by"
      : `${dollars(estimated_cost)}, the most it could cost if the definition's token estimates are right and no reply has to be asked for twice`;
  const most =
    in_dollars === null
      ? "What that is in US dollars isn't known, because a model has no price in `.sonometer/sonometer.toml`."
      : `At the dearest price of these models, that is ${dollars(in_dollars)}.`;
  return [
    `A live run of \`${of.eval}\` calls these models at Cloudflare and spends money:`,
    "",
    ...roles.map(([role, model]) => `  ${role.padEnd(width)}  ${model}`),
    "",
    `Trials: ${trials.toLocaleString("en-US")} at most, with those of its controls and reference cases.`,
    `Estimated cost: ${estimate}.`,
    `Budget: ${amountOf(budget)}.${budget.unit === "usd" ? "" : ` ${most}`}`,
    ...(oldest_price === null
      ? []
      : [
          `Prices: the oldest was read on ${oldest_price}. Check that it still holds.${budget.unit === "usd" ? " Sonometer counts with these prices, so if one has gone up, the run can spend more than its budget." : ""}`,
        ]),
    "",
    "The run stops before its budget is passed, unless a single last call uses more than its text allows. Before each call, Sonometer sets aside the most that the call should be able to use, which goes by the length of its text and its limit on output.",
    "Some models think before they answer, and that is charged too. Cloudflare doesn't say whether its limit on output covers it. With such a model, the run may spend more than this budget without noticing.",
    "",
    `Type yes to spend up to ${amountOf(budget)}`,
  ]
    .map(escaped)
    .join("\n");
}

/**
 * Asks, and gives the sentence that says why nothing starts. Nothing is given
 * for the one answer that starts it, a line that is `yes` and no more.
 */
export async function ask(
  of: Question,
  input: Readable,
  tell: (line: string) => void,
): Promise<string | undefined> {
  const { promise, resolve } = Promise.withResolvers<string | undefined>();
  const nothing = (why: string) => resolve(`${why}, so nothing was sent and nothing was spent.`);
  const lines = createInterface({ input });
  const onInterrupt = () => nothing("Ctrl-C ended it at the question");
  // Before the question, so that no answer to it is missed.
  process.on("SIGINT", onInterrupt);
  lines.on("line", (line) => (line === "yes" ? resolve(undefined) : nothing("That wasn't `yes`")));
  const onClosed = () => nothing("Standard input closed without an answer");
  lines.on("close", onClosed);
  lines.on("error", onClosed);
  tell(questionText(of));
  try {
    return await promise;
  } finally {
    process.off("SIGINT", onInterrupt);
    lines.close();
  }
}
