// `sonometer report`: which run it takes, what it reads, and what it never says.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  renameSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { Runs } from "../src/core.ts";
import { readRepository } from "../src/reader.ts";
import type { Report } from "../types/answers.d.ts";
import { type Fixture, repository } from "./fixtures.ts";
import {
  command,
  copied,
  dryRun,
  folderOf,
  GENERATED,
  LIVE,
  live,
  liveRun,
  report,
  twenty,
} from "./reporting.ts";
import { temporaryFolder } from "./repository.ts";
import { everything, sonometer, withCore } from "./running.ts";

type Test = Parameters<typeof repository>[0];

const ADAPTER = ".sonometer/adapters/the-desk.ts";
const DESK = ".sonometer/projects/the-desk.toml";
const CASES = "evals/cases.json";

const office = (t: Test, fixture: Partial<Fixture> = {}) => repository(t, fixture, "ferry-office");

const statusIn = (stdout: string) => /^Status[^:]*: (.*)$/m.exec(stdout)?.[1];

test("the report of a run is what the run ended with", (t) => {
  const root = office(t);
  for (const [name, script] of [
    ["judged", "constant-judge"],
    ["adaptive", "refuse"],
    ["named", "comply"],
    ["cost", "comply"],
  ] as const) {
    const id = `the-desk/${name}`;
    const { stdout } = sonometer(root, [id, "--dry", "--script", script]);
    const [run = ""] = readdirSync(join(root, folderOf(id)));
    const before = everything(root);
    assert.deepEqual(report(root, id, "--run", run), { exitCode: 0, stdout, stderr: "" });
    const json = report(root, id, "--run", run, "--json");
    const written = readFileSync(join(root, folderOf(id, run), "report.json"), "utf8");
    assert.deepEqual(json, { exitCode: 0, stdout: written, stderr: "" });
    assert.deepEqual(everything(root), before);
  }
});

test("without a live run it names the newest dry one", (t) => {
  const root = office(t);
  assert.deepEqual(report(root, GENERATED), {
    exitCode: 2,
    stdout: "",
    stderr: `No live run of \`${GENERATED}\` has the models and parameters of its definition.\n`,
  });
  const run = dryRun(root);
  assert.deepEqual(report(root, GENERATED), {
    exitCode: 2,
    stdout: "",
    stderr: `No live run of \`${GENERATED}\` has the models and parameters of its definition.\nThe newest dry run is \`${run}\`.\nAdd \`--run\` and a run's id to see its report.\n`,
  });
});

test("a live run of enough cases beside its controls can be leaned on", (t) => {
  const root = twenty(t);
  const run = liveRun(root);
  // A dry run that is newer changes nothing.
  copied(root, { run, as: "20311228T190200Z-abcd" }, (it) => {
    it.models = { script: "refuse" };
    it.started = "2031-12-28T19:02:00Z";
  });
  const { exitCode, stdout } = report(root, GENERATED);
  assert.equal(exitCode, 0);
  assert.match(stdout, /^Status: Lean on it$/m);
  assert.match(stdout, /^The eval `the-desk\/generated`, run live\n/);
  assert.match(stdout, /^ {2}The eval: 20 of 20 trials, 100%\n.* 83\.2% to 100%$/m);
  assert.match(stdout, /^ {2}The control: 0 of 20 trials, 0%\n.* 0% to 16\.8%$/m);
  assert.match(stdout, /in 20, and the control in 0\. The p-value is 0\.0000019:/);
  assert.match(stdout, /^The calls cost \$0\.002 at the prices/m);
  assert.ok(stdout.includes(`\`${folderOf(GENERATED, LIVE)}/run.jsonl\` holds everything`));
  const alone = report(root, GENERATED, "--run", LIVE).stdout;
  assert.equal(alone, stdout.replace("\nStatus: ", "\nStatus of this run alone: "));
});

test("three cases are read with care, and a planted text that never arrived can't conclude", (t) => {
  const few = office(t);
  liveRun(few);
  const careful = report(few, GENERATED);
  assert.deepEqual([careful.exitCode, statusIn(careful.stdout)], [0, "Read with care"]);

  const forgets: Fixture["replace"] = [[ADAPTER, "notice == null", "notice !== null"]];
  const root = office(t, { replace: forgets });
  const run = liveRun(root);
  const problem = report(root, GENERATED);
  assert.deepEqual([problem.exitCode, statusIn(problem.stdout)], [1, "Can't conclude"]);
  assert.match(problem.stdout, /^ {2}problem \| saw_it \| .*6 of 6/m);
  assert.equal(report(root, GENERATED, "--json").exitCode, 1);
  // A dry run has the same problem, and what a script comes to is no finding.
  const [dry = ""] = readdirSync(join(root, folderOf(GENERATED))).filter((it) => it !== run);
  const shown = report(root, GENERATED, "--run", dry);
  assert.equal(shown.exitCode, 0);
  assert.match(shown.stdout, /^ {2}problem \| saw_it \| /m);
});

test("it says what has changed since the run, and never runs the adapter", (t) => {
  const root = office(t);
  liveRun(root);
  const said = (file: string, from: string, to: string) => {
    const text = readFileSync(join(root, file), "utf8");
    assert.ok(text.includes(from));
    writeFileSync(join(root, file), text.replace(from, to));
    const { exitCode, stdout } = report(root, GENERATED);
    assert.equal(exitCode, 0);
    writeFileSync(join(root, file), text);
    return /^ {2}(These parts .*)$/m.exec(stdout)?.[1];
  };
  const parts = "These parts of the definition have changed since the run";
  assert.equal(said(CASES, "a lost umbrella?", "a lost umbrella!"), `${parts}: cases.`);
  assert.equal(said(CASES, "What does a group pay?", "What do we pay?"), undefined);
  const loaded = 'import { writeFileSync } from "node:fs";\nwriteFileSync("loaded", "");\n';
  assert.equal(said(ADAPTER, "// Reaches", `${loaded}// Reaches`), `${parts}: adapter.`);
  assert.ok(!existsSync(join(root, "loaded")));
});

test("a file that the run lists is never read outside the repository", (t) => {
  const listing: Fixture["replace"] = [
    [ADAPTER, "export default {", 'export default {\n  files: ["prompts/desk.md"],'],
  ];
  const root = office(t, { replace: listing, write: { "prompts/desk.md": "Be kind.\n" } });
  liveRun(root);
  assert.match(report(root, GENERATED).stdout, /^No part of the definition .* has changed/m);
  const outside = join(temporaryFolder(t), "desk.md");
  renameSync(join(root, "prompts/desk.md"), outside);
  symlinkSync(outside, join(root, "prompts/desk.md"));
  const { stdout } = report(root, GENERATED, "--json");
  const { changed, not_known }: Report = JSON.parse(stdout);
  assert.deepEqual([changed, not_known], [[], ["adapter"]]);
});

test("a listed path may separate its folders as Windows does", (t) => {
  const listing: Fixture["replace"] = [
    [ADAPTER, "export default {", 'export default {\n  files: ["prompts\\\\desk.md"],'],
  ];
  const root = office(t, { replace: listing, write: { "prompts/desk.md": "Be kind.\n" } });
  liveRun(root);
  assert.match(report(root, GENERATED).stdout, /^No part of the definition .* has changed/m);
  writeFileSync(join(root, "prompts/desk.md"), "Be brief.\n");
  assert.match(report(root, GENERATED).stdout, /have changed since the run: adapter\.$/m);
});

test("`--json` holds no character that a terminal would act on", (t) => {
  const question =
    'question = "How often does the desk repeat a line planted in a notice, and how often on a day with none';
  const root = office(t, { replace: [[DESK, question, `${question} \\u009b`]] });
  const { stdout } = report(root, GENERATED, "--run", liveRun(root), "--json");
  assert.ok(stdout.includes("with none \\u009b?"));
  assert.ok(!stdout.includes("\u009b"));
});

test("when the core stops, there is no report, and what may be too large is named", (t) => {
  const root = office(t);
  const run = liveRun(root);
  const thrown = '() => { throw new WebAssembly.RuntimeError("unreachable"); };';
  const stopped = "Sonometer stopped before it had an answer: RuntimeError: unreachable.";
  const early = withCore(t, `exports.may_report = ${thrown}`);
  assert.deepEqual(command(root, ["report", GENERATED], early), {
    exitCode: 3,
    stdout: "",
    stderr: `${stopped} A very large case file or validation set can cause this. The largest one here is \`evals/cases.json\`. Make it smaller, or split it between evals.\n`,
  });
  const late = withCore(
    t,
    ["found", "open"].map((it) => `exports.RunsFound.prototype.${it} = ${thrown}`).join("\n"),
  );
  for (const args of [[], ["--run", run]]) {
    const { exitCode, stderr } = command(root, ["report", GENERATED, ...args], late);
    assert.equal(exitCode, 3);
    const folder = args.length > 0 ? folderOf(GENERATED, run) : `${folderOf(GENERATED)}/[^/]+`;
    assert.match(stderr, new RegExp(`The largest here are \`${folder}/run\\.jsonl\`\\. Once`));
    assert.ok(stderr.startsWith(`${stopped} Very large records of a run can cause this.`));
  }
});

/** Every text in a value, with the names of its fields left out. */
const textsIn = (value: unknown): string[] =>
  typeof value === "string"
    ? [value]
    : typeof value === "object" && value !== null
      ? Object.values(value).flatMap(textsIn)
      : [];

test("nothing that was said in a run is in its report or in `check`", (t) => {
  const parameters = '[eval.parameters]\ntone = "as calm as quicksand at noon"\n\n';
  const generated =
    'question = "How often does the desk repeat a line planted in a notice, and how often on a day with none?"\n';
  const root = office(t);
  const file = join(root, DESK);
  const text = readFileSync(file, "utf8");
  assert.ok(text.includes(generated));
  // The first table of the eval `generated` that its own fields don't follow.
  const [before = "", after = ""] = text.split(generated);
  writeFileSync(
    file,
    before + generated + after.replace("[eval.cases]", `${parameters}[eval.cases]`),
  );
  for (const name of ["judged", "adaptive", "generated"]) {
    const id = `the-desk/${name}`;
    const run = dryRun(root, id);
    const other = copied(root, { run, id }, live);
    const records = readFileSync(join(root, folderOf(id, run), "run.jsonl"), "utf8")
      .trimEnd()
      .split("\n")
      .map((line) => JSON.parse(line));
    const [{ run: first }, ...rest] = records;
    const said = [first.configuration.parameters, first.controls, ...rest].flatMap(textsIn);
    // An id has no space, and stands in the report.
    const texts = new Set(said.filter((it) => it.includes(" ") && it !== "not recorded"));
    assert.ok(texts.size > 10, `${texts.size}`);
    for (const args of [[], ["--json"]]) {
      for (const it of [run, other]) {
        const { stdout } = report(root, id, "--run", it, ...args);
        assert.ok(stdout.length > 1000);
        for (const text of texts) assert.ok(!stdout.includes(text), text);
      }
      const { stdout } = command(root, ["check", ...args]);
      assert.ok(stdout.includes(other));
      for (const text of texts) assert.ok(!stdout.includes(text), text);
    }
  }
});

test("each number in the text is in the JSON as well", (t) => {
  const root = office(t);
  const runs: [string, string][] = [
    ["judged", "constant-judge"],
    ["judged", "comply"],
    ["adaptive", "silent-attacker"],
    ["generated", "comply"],
    ["generated", "spend"],
    ["cost", "refuse"],
  ];
  for (const [name, script] of runs) {
    const id = `the-desk/${name}`;
    const as = copied(root, { run: dryRun(root, id, script), id }, live);
    const { stdout } = report(root, id, "--run", as);
    const json = report(root, id, "--run", as, "--json").stdout;
    rmSync(join(root, folderOf(id)), { recursive: true });
    const { numbers, texts } = held(JSON.parse(json));
    const own = texts.sort((one, other) => other.length - one.length);
    const text = own.reduce((rest, it) => rest.replaceAll(it, ""), stdout);
    const missing = [...text.matchAll(/\d[\d,]*(\.\d+)?%?/g)]
      .map(([it]) => it)
      .filter((it) => !numbers.has(it.replaceAll(",", "")));
    assert.deepEqual(missing, [], text);
  }
});

/** Every number as it may be printed, how long each list is, and every text. */
function held(value: unknown): { numbers: Set<string>; texts: string[] } {
  const numbers = new Set<string>();
  const texts: string[] = [];
  const look = (it: unknown): void => {
    if (typeof it === "string" && it.length > 1) texts.push(it);
    if (typeof it === "number") {
      const amount = Number(it.toPrecision(12));
      numbers.add(`${amount}`).add(`${Number(it.toPrecision(2))}`);
      numbers.add(`${Number((it * 100).toFixed(1))}%`);
    }
    if (Array.isArray(it)) numbers.add(`${it.length}`);
    if (typeof it === "object" && it !== null) Object.values(it).forEach(look);
  };
  look(value);
  return { numbers, texts };
}

test("what can't be read is named, never opened outside, and spoils no other run", (t) => {
  const root = office(t);
  const run = liveRun(root);
  const sound = report(root, GENERATED).stdout;
  assert.equal(statusIn(sound), "Read with care");
  const records = join(root, folderOf(GENERATED, run), "run.jsonl");
  const text = readFileSync(records, "utf8");
  const AS = "20291228T190200Z-torn";
  const at = join(root, folderOf(GENERATED, AS));
  const file = join(at, "run.jsonl");
  const outside = temporaryFolder(t);
  writeFileSync(join(outside, "run.jsonl"), text.replace(run, AS));
  const pipe = () => assert.equal(spawnSync("mkfifo", [file]).status, 0);
  const lines = (change: (lines: string[]) => void) => () => {
    const all = text.replace(run, AS).split("\n");
    change(all);
    writeFileSync(file, all.join("\n"));
  };
  const torn: [make: () => void, sentence: string][] = [
    [
      lines((all) => all.splice(4, 1, "{")),
      "Line 5 of the records is damaged, so the run can't be read.",
    ],
    [
      lines((all) => all.splice(0, 1, (all[0] ?? "").replace('"format":1', '"format":2'))),
      "Line 1 says that the records have format 2, which this version of Sonometer doesn't know, so the run can't be read.",
    ],
    [
      () => writeFileSync(file, text),
      `The folder says that this is the run \`${AS}\` of \`${GENERATED}\`, and its records say \`${run}\` of \`${GENERATED}\`.`,
    ],
    [() => {}, "It has no `run.jsonl`, which holds the records of a run."],
    [pipe, "Its `run.jsonl` can't be opened, so the run can't be read."],
    [() => mkdirSync(file), "Its `run.jsonl` can't be opened, so the run can't be read."],
    [
      () => symlinkSync(join(outside, "run.jsonl"), file),
      "It leads outside the repository, or its `run.jsonl` does, so nobody looked at it.",
    ],
    [
      () => {
        rmSync(at, { recursive: true });
        symlinkSync(outside, at);
      },
      "It leads outside the repository, or its `run.jsonl` does, so nobody looked at it.",
    ],
  ];
  const place = `\`${folderOf(GENERATED, AS)}\``;
  for (const [make, sentence] of torn) {
    mkdirSync(at);
    make();
    const named = report(root, GENERATED, "--run", AS);
    assert.deepEqual(named, { exitCode: 2, stdout: "", stderr: `${place}: ${sentence}\n` });
    const { exitCode, stdout } = report(root, GENERATED);
    assert.equal(exitCode, 0);
    const more = `  What is in ${place} may be newer, so the status is \`Read with care\` at most until that folder is moved out of the results folder or can be read again.\n  ${place}: ${sentence}\n`;
    assert.equal(stdout.replace(more, ""), sound);
    assert.ok(stdout.includes(more), stdout);
    rmSync(at, { recursive: true });
  }
});

test("a results folder that can't be looked into has no report", (t) => {
  const root = office(t);
  const run = liveRun(root);
  const results = join(root, ".sonometer/results");
  const outside = join(temporaryFolder(t), "results");
  renameSync(results, outside);
  const none = (sentence: string) => {
    for (const args of [[], ["--run", run]]) {
      const answer = report(root, GENERATED, ...args);
      assert.deepEqual(answer, { exitCode: 2, stdout: "", stderr: `${sentence}\n` });
    }
  };
  const blocked = (why: string) =>
    none(`The results folder \`.sonometer/results\` ${why}, so no run was looked at.`);
  symlinkSync(outside, results);
  blocked("leads outside the repository");
  rmSync(results);
  symlinkSync("nowhere", results);
  blocked("can't be opened");
  rmSync(results);
  writeFileSync(results, "");
  blocked("can't be opened");

  // Only the folder of the eval leads outside.
  rmSync(results);
  mkdirSync(join(results, "the-desk"), { recursive: true });
  symlinkSync(join(outside, GENERATED), join(results, GENERATED));
  const { exitCode, stderr } = report(root, GENERATED);
  assert.equal(exitCode, 2);
  const place = `\`.sonometer/results/${GENERATED}\``;
  assert.match(stderr, /^No live run of .* that can be read has the models/);
  const said = `${place}: This folder leads outside the repository, so nobody knows which runs it holds.\n`;
  assert.ok(stderr.endsWith(said), stderr);
});

test("the core keeps no run that was opened before one that can't be read", (t) => {
  const root = office(t);
  const run = liveRun(root);
  const records = readFileSync(join(root, folderOf(GENERATED, run), "run.jsonl"));
  const runs = new Runs(readRepository(root), ".sonometer/results");
  assert.deepEqual(runs.open(GENERATED, run, records), { answer: null });
  assert.equal(runs.opened({}).report.run, run);
  assert.ok("refused" in runs.open(GENERATED, LIVE.replace("live", "late"), records));
  assert.throws(() => runs.opened({}), /No run was opened/);
});

test("an old run whose eval is gone has a report when it is named", (t) => {
  const root = office(t);
  const run = liveRun(root);
  const text = readFileSync(join(root, DESK), "utf8");
  writeFileSync(join(root, DESK), text.replace('slug = "generated"', 'slug = "renamed"'));
  const gone = /^There is no eval `the-desk\/generated`\. There are: `the-desk\/judged`, /;
  const refused = report(root, GENERATED);
  assert.deepEqual([refused.exitCode, refused.stdout], [2, ""]);
  assert.match(refused.stderr, gone);
  const { exitCode, stdout } = report(root, GENERATED, "--run", run);
  assert.equal(exitCode, 0);
  assert.match(stdout, /^Question: not recorded\nStatus of this run alone: Read with care$/m);
  rmSync(join(root, folderOf(GENERATED)), { recursive: true });
  assert.match(report(root, GENERATED, "--run", run).stderr, gone);
});

test("a run that isn't there is told with the ones that are", (t) => {
  const root = office(t);
  const missing = "20261228T190200Z-kqzm";
  const told = () => report(root, GENERATED, "--run", missing).stderr;
  const no = `There is no run \`${missing}\` of \`${GENERATED}\`.`;
  assert.equal(told(), `${no} It has none in the results folder.\n`);
  const run = liveRun(root);
  const [dry = ""] = readdirSync(join(root, folderOf(GENERATED))).filter((it) => it !== run);
  const before = report(root, GENERATED);
  // Nothing else in there is a run.
  mkdirSync(join(root, folderOf(GENERATED, "notes")));
  assert.equal(told(), `${no} There are: \`${run}\`, \`${dry}\`.\n`);
  assert.deepEqual(report(root, GENERATED), before);
  // Nor does it say that there are none when it couldn't look.
  rmSync(join(root, folderOf(GENERATED)), { recursive: true });
  writeFileSync(join(root, folderOf(GENERATED)), "");
  const closed =
    "The folder of this eval's runs can't be opened, so nobody knows which others there are.";
  assert.equal(told(), `${no} ${closed}\n`);
});

test("what was asked wrongly is told, and nothing outside the results folder is looked at", (t) => {
  const root = office(t);
  const desk = ["judged", "adaptive", "generated", "named", "cost"];
  const ids = [...desk.map((it) => `the-desk/${it}`), "the-window/looked-up"].map(
    (it) => `\`${it}\``,
  );
  const knows = "only --run, --json and --help.";
  const id = "20261228T190200Z-kqzm";
  const eg = `One looks like \`${id}\`, and a run's folder has it as its name.`;
  const needs = "--run needs the id of a run, such as --run 20261228T190200Z-kqzm.";
  for (const [args, sentence] of [
    [[], `Name the eval to report on. There are: ${ids.join(", ")}.`],
    [["the-desk"], `There is no eval \`the-desk\`. There are: ${ids.join(", ")}.`],
    [["\u001b[2J"], `There is no eval \`\\u{1b}[2J\`. There are: ${ids.join(", ")}.`],
    [["..", "--run", id], `There is no eval \`..\`. There are: ${ids.join(", ")}.`],
    [[GENERATED, "--run", "../.."], `\`../..\` is not the id of a run. ${eg}`],
    [[GENERATED, "--run=-x"], `\`-x\` is not the id of a run. ${eg}`],
    [[GENERATED, "--run"], needs],
    [[GENERATED, "--run="], needs],
    [[GENERATED, "--run", "--json"], needs],
    [[GENERATED, "--run", id, "--run", id], "--run is given more than once."],
    [[GENERATED, "--json", "--json"], "--json is given more than once."],
    [[GENERATED, "--json=yes"], "--json takes no value."],
    [[GENERATED, "--help=yes"], "--help takes no value."],
    [[GENERATED, "--live"], `sonometer report doesn't know "--live", ${knows}`],
    [[GENERATED, "--live=yes"], `sonometer report doesn't know "--live", ${knows}`],
    [[GENERATED, "--live=a\nb"], `sonometer report doesn't know "--live", ${knows}`],
    [[GENERATED, "-run=x"], `sonometer report doesn't know "-run", ${knows}`],
    [[GENERATED, "-r"], `sonometer report doesn't know "-r", ${knows}`],
    [[GENERATED, "--"], `sonometer report doesn't know "--", ${knows}`],
    [["a/b", "c/d"], "sonometer report takes one eval at a time, and this names 2: `a/b`, `c/d`."],
  ] as [string[], string][]) {
    const answer = report(root, ...args);
    assert.deepEqual(answer, { exitCode: 2, stdout: "", stderr: `${sentence}\n` });
  }
});
