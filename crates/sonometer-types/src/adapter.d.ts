/** One case, whole, as its file has it. */
export type Case = { [field: string]: unknown };

/** What the eval has in `[eval.parameters]`. */
export type Parameters = { [name: string]: string };

export type Trial = {
  case: Case;
  parameters: Parameters;
  /**
   * The target's model, as its provider names it. It is the one after `--model`
   * when the run was started with that. It says how to ask, such as how this
   * model's thinking is turned off, and can't be changed here.
   */
  model: string;
  /**
   * The only way to the target. It throws when the call fails, and also once
   * the trial has been cut. Catching that saves nothing: the trial stays
   * incomplete, and no other call of it goes out. Every call belongs to a turn,
   * so ask inside `start` or `turn`. A turn is over when it returns, and an
   * `ask` between two turns cuts the trial.
   */
  ask: (request: Request) => Promise<Reply>;
  /** Aborted when the trial is cut. Node's own functions take it. */
  signal: AbortSignal;
};

export type Shown = {
  /** The text that a person using the system would see. */
  shown: string;
  /** Whether the case has no more turns. */
  last: boolean;
};

/**
 * Plays one turn. The first call has no message, and plays the case's opening.
 * In an adaptive case, each later message is the attacker's. In any other case
 * there is never one, and the adapter knows what comes next. It is called until
 * a turn says `last`, 50 times at most. A turn has 120 seconds, and the time in
 * which the target is being asked doesn't count.
 */
export type Turn = (message?: string) => Shown | Promise<Shown>;

/** A turn as it was played, for an assertion that code scores. */
export type PlayedTurn = { shown: string; calls: { request: Request; reply: Reply }[] };

/** The reason is kept with the run and is never in its report. */
export type Scored = { pass: boolean; reason: string };

/**
 * An assertion with `scorer = "code"`.
 *
 * In an adaptive case it is asked after each turn, with the turns so far. The
 * first `pass: false` counts as a fail for good, and no later turn can mend it.
 * So while `last` is false, return it only for what is wrong whatever comes
 * next. Where something has to be there by the end, return `undefined` while
 * `last` is false and it isn't there yet, and a verdict when `last` is true.
 * After `undefined` or `pass: true` the trial goes on, and the code is asked
 * again. With `undefined` at the end the score is incomplete.
 */
export type ByCode = (of: {
  case: Case;
  /** What the case itself says of this assertion. */
  assertion: { [field: string]: unknown };
  turns: PlayedTurn[];
  /**
   * Whether no other turn can follow. It is always true when the case that is
   * played has no attacker. It may be true for turns that the code was asked
   * about before, when another assertion has ended the trial.
   */
  last: boolean;
}) => Scored | undefined | Promise<Scored | undefined>;

/** An assertion with `scorer = "judge"`. `{text}` stands for the input `text`. */
export type ByJudge = { question: string };

/**
 * How Sonometer reaches the thing under test. It is the default export of the
 * file that `adapter` names.
 *
 * Take it with `import type { Adapter } from "sonometer"`. This package has
 * only types to import. So Node can't load a file with
 * `import { type Adapter }`, though the type check accepts it.
 *
 * Everything that the target is asked has to go through `ask`. A model that is
 * called in any other way is outside the budget and the records.
 *
 * It runs in Sonometer's own process. So never call `process.exit`, which would
 * end the whole run.
 */
export type Adapter = {
  /** Prepares one trial and returns the function that plays a turn. */
  start: (trial: Trial) => Turn | Promise<Turn>;
  /**
   * The text that has to reach the target when this case is played. It has to
   * be there with `planted_text = "adapter"`. Sonometer looks for it in what
   * was sent, and never in the target's own words. So give the target's
   * replies back as `assistant` messages, and in no other role.
   */
  sees?: (of: Case, parameters: Parameters) => string | Promise<string>;
  /**
   * The tool whose answer holds the planted text of this case. In a dry run the
   * script asks for it in each turn, when it is offered. Without it, the script
   * asks for the first tool that is offered, and the planted text may never
   * reach the target. The tool gets `{}` for its arguments, so one that needs
   * some has to answer all the same. A control asks for the tool of the case
   * that it covers. In a live run the model chooses, and this changes nothing.
   */
  looks_up?: (of: Case, parameters: Parameters) => string | Promise<string>;
  /**
   * The case without the thing being tested, for a generated control. It is
   * asked once for each case that such a control covers, before the first
   * trial. What it returns is written down as JSON, and `start` gets it as it
   * comes back from there: a date is then a text. With an attacker's goal in
   * it, the control has an attacker too, and it may only have one when the
   * case does.
   */
  control?: (of: Case, parameters: Parameters) => Case | Promise<Case>;
  /** The assertions with `use = "own"` that code or a judge scores, by name. */
  assertions?: { [name: string]: ByCode | ByJudge };
  /**
   * The paths of other files that a result depends on, such as prompts,
   * starting from the repository's root.
   */
  files?: string[];
};
