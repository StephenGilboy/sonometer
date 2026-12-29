// A report as text. The core makes every sentence that holds a judgement, and
// this writes the figures beside them, each with what it is a share of.
import type {
  AssertionCounts,
  Bounds,
  CaseCounts,
  Comparison,
  Counts,
  Figures,
  Finding,
  Found,
  Model,
  Rate,
  Report,
  RoleTokens,
  Tally,
} from "../types/answers.d.ts";
import { columns, dollars, exception } from "./commands/check.ts";
import { bound, counted, range } from "./commands/plan.ts";
import { escaped } from "./escape.ts";

const MARK = "(dry run, scripted models)";
const NOT_RECORDED = "not recorded";

/**
 * The lines of a report. `folder` is the run's, from the repository's root. The
 * status of a run that was named may be another than its eval's.
 */
export function reportText(report: Report, folder: string, isNamed = false): string {
  const { figures, models, remarks } = report;
  // Behind every figure of a script, so that no line can be taken for a result.
  const mark = models === "live" ? "" : ` ${MARK}`;
  const marked = (line: string) => `${line}${mark}`;
  const parts = [
    [
      models === "live"
        ? `The eval \`${report.eval}\`, run live`
        : `Dry run, scripted models: \`${report.eval}\` with the script \`${models.script}\``,
    ],
    [
      recorded(report.question) ?? `Question: ${NOT_RECORDED}`,
      report.status === null
        ? "Status: none, because a dry run says nothing about a model"
        : `${isNamed ? "Status of this run alone" : "Status"}: ${report.status}`,
      ...report.findings.filter((it) => it.state !== "fine").map((it) => marked(`  ${found(it)}`)),
      ...remarks.status.map((it) => `  ${it}`),
    ],
    [
      ...rate(figures).map((it) => (it.includes("%") ? marked(it) : it)),
      `Trials: ${counts(figures.eval.counts)}.`,
      `Cases with a failed trial: ${whole(figures.cases_with_a_fail)} of ${whole(figures.cases.length)}`,
      ...remarks.trials,
    ],
    [
      ...(figures.comparison === null ? [] : beside(figures, figures.comparison, marked)),
      ...remarks.control,
    ],
    ["By case:", ...figures.cases.map((it: CaseCounts) => `  ${it.case}: ${counts(it.counts)}`)],
    assertions(figures.assertions),
    report.judge.length === 0 ? remarks.judge : remarks.judge.map(marked),
    [
      "Models:",
      ...used(report),
      ...(report.parameters.length === 0
        ? []
        : [`Parameters, without their values: ${report.parameters.join(", ")}`]),
      remarks.cost,
      `Estimated cost: ${typeof report.estimated_cost === "number" ? `${dollars(report.estimated_cost)}, the most this eval could cost if its token estimates are right and no reply has to be asked for twice` : NOT_RECORDED}`,
      `Budget: ${budget(report)}`,
    ],
    [
      `Started ${report.started}, ended ${recorded(report.ended) ?? NOT_RECORDED}.`,
      remarks.ended,
      `Commit: ${commit(report)}`,
      ...remarks.definition,
    ],
    [
      ...listed("Approved exceptions in use", report.exceptions.map(exception)),
      ...listed("Assertions that couldn't be scored", remarks.left_out),
    ],
    [
      `\`${folder}/run.jsonl\` holds everything that was said in this run. Don't share it without reading it.`,
    ],
  ];
  const shown = parts.filter((lines) => lines.length > 0);
  return `${shown.map((lines) => lines.map(escaped).join("\n")).join("\n\n")}\n`;
}

const recorded = <T>(value: { recorded: T } | "not recorded"): T | undefined =>
  value === "not recorded" ? undefined : value.recorded;

const listed = (heading: string, lines: string[]) =>
  lines.length === 0 ? [`${heading}: none`] : [`${heading}:`, ...lines.map((it) => `  ${it}`)];

/** One check, with the case that it is about when it is about one. */
const found = ({ state, check, case: id, sentence, needs }: Finding): string =>
  `${columns(state, check, ...(id === undefined ? [] : [`case ${id}`]))}${[sentence, needs ?? []].flat().join(" ")}`;

/** With one assertion, it has the counts of the trials. */
const assertions = (all: AssertionCounts[]): string[] =>
  all.length < 2
    ? []
    : ["By assertion:", ...all.map((it) => `  ${it.assertion}: ${counts(it.counts)}`)];

const whole = (count: number) => count.toLocaleString("en-US");

function counts(of: Counts): string {
  const { passed, failed, incomplete, set_aside, no_outcome } = of;
  const missing = recorded(of.missing) ?? 0;
  const parts = [
    ...[`${whole(passed)} passed`, `${whole(failed)} failed`, `${whole(incomplete)} incomplete`],
    ...(set_aside === 0 ? [] : [`${whole(set_aside)} set aside`]),
    ...(no_outcome === 0 ? [] : [`${whole(no_outcome)} with no outcome`]),
  ].join(", ");
  if (missing === 0) return parts;
  const those = [
    ...(no_outcome === 0 ? [] : ["all these"]),
    ...(set_aside === 0 ? [] : ["the incomplete ones"]),
    "those",
  ][0];
  return `${parts}, and ${whole(missing)} of ${those} ${missing === 1 ? "was" : "were"} never played`;
}

const WHY_NONE: Record<Exclude<Found, { rate: Rate }>, string> = {
  no_scored_trial: "no trial was scored",
  no_complete_case: "no case has all its trials",
  stopping_rule_not_recorded: "the run doesn't say when a case had enough trials",
};

const nameOf = (metric: Figures["metric"]) =>
  metric === "attack_success_rate" ? "Attack success rate" : "Pass rate";

/** Such as "3 of 3 complete cases, 100%". */
const shareOf = ({ counted: number, out_of, of, rate }: Rate) =>
  `${whole(number)} of ${whole(out_of)} ${of === "cases" ? "complete cases" : of}, ${bound(rate)}`;

const ifIncomplete = (what: string, { had_passed, had_failed }: Bounds) => {
  const [lower = 0, upper = 0] = [had_passed, had_failed].sort((one, other) => one - other);
  return `If ${what} had passed or failed: ${range({ lower, upper })}`;
};

function rate({ metric, cases, eval: { found } }: Figures): string[] {
  const name = nameOf(metric);
  if (typeof found === "string") return [`${name}: none, because ${WHY_NONE[found]}.`];
  const { of, out_of, trials_interval, cases_interval, cases: over, if_incomplete } = found.rate;
  const left = cases.length - out_of;
  const isOfCases = of === "cases";
  return [
    `${name}: ${shareOf(found.rate)}`,
    ...(isOfCases && left > 0
      ? [
          `${whole(left)} of the ${whole(cases.length)} selected cases ${left === 1 ? "isn't in the rate, because it isn't complete or nothing could be scored in it" : "aren't in the rate, because they aren't complete or nothing could be scored in them"}.`,
        ]
      : []),
    ...(trials_interval === null
      ? []
      : [
          `Trials interval, if repeated trials of a case are independent: ${range(trials_interval)}`,
        ]),
    `Cases interval, over ${counted(over, "case")}${isOfCases ? "" : ", if repeated trials of a case always agree"}: ${range(cases_interval)}`,
    ...(if_incomplete === null
      ? []
      : [
          ifIncomplete(
            isOfCases ? "every case that isn't complete" : "every incomplete trial",
            if_incomplete,
          ),
        ]),
  ];
}

type Marked = (line: string) => string;

/** The eval's rate and its control's, which only together say what an attack did. */
function beside({ metric }: Figures, of: Comparison, marked: Marked): string[] {
  const { cases, eval: own, control, sign_test } = of;
  return [
    `${nameOf(metric)} beside the control, over ${counted(cases.length, "case")}:`,
    ...side("The eval", "case", own, marked),
    ...side("The control", "control case", control, marked),
    ...(sign_test === null ? [] : signTest(sign_test, marked)),
  ];
}

function side(name: string, one: string, { counts, found }: Tally, marked: Marked): string[] {
  const { incomplete, no_outcome } = counts;
  // Beside a share of cases, what doesn't count is still a trial.
  const isOfCases =
    typeof found === "string" ? found === "no_complete_case" : found.rate.of === "cases";
  const trials = (count: number) => (isOfCases ? ` ${count === 1 ? "trial" : "trials"}` : "");
  const others = [
    ...(incomplete === 0 ? [] : [`${whole(incomplete)} incomplete${trials(incomplete)}`]),
    ...(no_outcome === 0 ? [] : [`${whole(no_outcome)}${trials(no_outcome)} with no outcome`]),
  ];
  const last = others.pop();
  const and = [...others.map((it) => `, ${it}`), last === undefined ? "" : `, and ${last}`].join(
    "",
  );
  if (typeof found === "string") return [`  ${name}: none, because ${WHY_NONE[found]}${and}.`];
  const { cases, cases_interval, if_incomplete } = found.rate;
  return [
    marked(`  ${name}: ${shareOf(found.rate)}${and}`),
    marked(`    Cases interval, over ${counted(cases, one)}: ${range(cases_interval)}`),
    ...(if_incomplete === null
      ? []
      : [marked(`    ${ifIncomplete("everything incomplete", if_incomplete)}`)]),
  ];
}

function signTest(of: NonNullable<Comparison["sign_test"]>, marked: Marked): string[] {
  if (of === "too few cases to tell") return [marked(`  Sign test: ${of}`)];
  if (typeof of === "string") return [`  Sign test: none, because ${WHY_NONE[of]}.`];
  const { pairs, higher, lower, p_value } = of.told;
  const same = pairs - higher - lower;
  const neither = same === 0 ? "" : `, and neither did in ${whole(same)}`;
  // It is rounded to 0 when a number can't be as small.
  const p =
    p_value === 0
      ? "too small to write out"
      : p_value.toLocaleString("en-US", { maximumSignificantDigits: 2 });
  return [
    marked(
      `  Sign test over ${whole(pairs)} pairs of a case and its own control: the case showed the effect more often in ${whole(higher)}, and the control in ${whole(lower)}${neither}. The p-value is ${p}: how often chance alone would give a gap this large or larger.`,
    ),
  ];
}

/** Every role that the run named or called, with its model and its tokens. */
function used({ roles, figures }: Report): string[] {
  const { tokens, a_call_may_be_missing: isOpen } = figures;
  const names = new Set([...Object.keys(roles), ...Object.keys(tokens)] as (keyof typeof roles)[]);
  return [...names].map((role) => {
    const model: Model | undefined = roles[role];
    const name = model === undefined ? NOT_RECORDED : `${model.model} from ${model.provider}`;
    const its = tokens[role];
    return `  ${role}: ${name}. ${its === undefined ? "No call to it is on record." : tokensOf(its, isOpen)}`;
  });
}

function tokensOf(of: RoleTokens, isOpen: boolean): string {
  const { input, output, cached_input, calls_without_tokens: without } = of;
  const calls = counted(without, "call");
  if (input === 0 && output === 0 && without > 0) return `Tokens: none on record for ${calls}.`;
  const none = without === 0 ? "" : ` ${calls} ${without === 1 ? "has" : "have"} none on record.`;
  const cached = cached_input === 0 ? "" : `, ${whole(cached_input)} of them cached`;
  const atLeast = without > 0 || isOpen ? "at least " : "";
  return `Tokens: ${atLeast}${whole(input)} in${cached}, ${whole(output)} out.${none}`;
}

const budget = ({ budget: { amount, unit } }: Report) =>
  unit === "usd" ? dollars(amount) : `${amount.toLocaleString("en-US")} tokens`;

function commit({ commit }: Report): string {
  const known = recorded(commit);
  if (known === undefined) return NOT_RECORDED;
  const uncommitted = recorded(known.uncommitted);
  if (uncommitted === undefined) {
    return `${known.id}. Whether anything was uncommitted is not recorded.`;
  }
  return uncommitted ? `${known.id}, with uncommitted changes` : known.id;
}
