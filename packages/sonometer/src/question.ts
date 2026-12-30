// What a person reads before a live run spends anything, and their answer. No
// flag, variable or file answers for them.
import type { Readable } from "node:stream";
import { setImmediate } from "node:timers";
import type { Budget, Question } from "../types/answers.d.ts";
import { dollars } from "./commands/check.ts";
import type { Clock } from "./errors.ts";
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
      ? "not known. Most often a model has no price in `.sonometer/sonometer.toml`, and `sonometer check` lists every other reason"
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

/** In milliseconds. What was typed ahead is there by then. */
const EARLY = 100;

/**
 * Asks, and gives the sentence that says why nothing starts. Nothing is given
 * for the one answer that starts it, a line that is `yes` and no more. One that
 * was typed before the question is no answer to it.
 */
export async function ask(
  of: Question,
  input: Readable,
  tell: (line: string) => void,
  clock: Clock,
): Promise<string | undefined> {
  const { promise, resolve } = Promise.withResolvers<string | undefined>();
  const nothing = (why: string) => resolve(`${why}, so nothing was sent and nothing was spent.`);
  let isShown = false;
  let isOver = false;
  const show = () => {
    if (isOver) return;
    isShown = true;
    tell(questionText(of));
  };
  let typed = "";
  const onData = (chunk: Buffer | string) => {
    if (!isShown) return nothing("Something was typed before the question was shown");
    typed += chunk;
    // Without a line break nobody has pressed Enter.
    const end = typed.search(/[\r\n]/);
    if (end === -1) return;
    if (typed.slice(0, end) === "yes") resolve(undefined);
    else nothing("That wasn't `yes`");
  };
  const onClosed = () => nothing("Standard input closed without an answer");
  const onInterrupt = () => nothing("Ctrl-C ended it at the question");
  const closings = ["end", "close", "error"];
  process.on("SIGINT", onInterrupt);
  for (const it of closings) input.on(it, onClosed);
  input.on("data", onData);
  // Input that waits is read before `setImmediate`, also when the process stood
  // still for so long that its timer is late.
  const cancel = clock.after(EARLY, () => void setImmediate(show));
  try {
    return await promise;
  } finally {
    isOver = true;
    cancel();
    process.off("SIGINT", onInterrupt);
    for (const it of closings) input.off(it, onClosed);
    input.off("data", onData);
    input.pause();
  }
}
