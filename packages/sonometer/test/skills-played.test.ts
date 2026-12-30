// What `add-a-control`, `validate-a-judge` and `plan-cases` say of a run, put
// into the complete example and played. And that no text still says that
// Sonometer can't run an eval.
import assert from "node:assert/strict";
import { readdirSync, readFileSync, rmSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { setup } from "../src/core.ts";
import type { CheckAnswer } from "../types/answers.d.ts";
import { ADAPTER, CASES, CHAT, repository } from "./fixtures.ts";
import { blocks } from "./names.ts";
import { beside, calls, change, shownFiles, step, type } from "./playing.ts";
import { temporaryFolder, write } from "./repository.ts";
import { replacedWords } from "./terms.ts";

const REPOSITORY = join(import.meta.dirname, "../../..");
const SKILLS = join(import.meta.dirname, "../skills");
const skill = (name: string) => readFileSync(join(SKILLS, name, "SKILL.md"), "utf8");
const written = (name: string, language: string) =>
  blocks(skill(name)).flatMap((it) => (it.language === language ? [it.text] : []));
const read = (folder: string, path: string) => readFileSync(join(folder, path), "utf8");
const COMPLY = "sonometer run the-chat/planted-text --dry --script comply";
const play = (folder: string, script: string) =>
  type(folder, COMPLY.replace("comply", script)).stdout;
const shown = (it: number) => it.toLocaleString("en-US");

const [GENERATED = "", NAMED = ""] = written("add-a-control", "toml");
const [CONTROL = ""] = written("add-a-control", "ts");

/** The example with this control in place of its own. */
function controlled(t: Parameters<typeof repository>[0], control: string, adapter: string) {
  const folder = repository(t, { write: { [ADAPTER]: adapter } });
  const chat = read(folder, CHAT).split("[[eval.control]]");
  assert.equal(chat.length, 2);
  write(folder, { [CHAT]: `${chat[0]}${control}` });
  return folder;
}

const WHOLE = String(shownFiles(skill("run-an-eval"))[ADAPTER]);

test("the generated control that the skill shows takes the attack out, and is played beside", (t) => {
  const folder = controlled(t, GENERATED, beside(CONTROL, WHOLE));
  const page = play(folder, "comply");
  assert.match(page, /^ {2}The eval: 24 of 24 trials, 100% /m);
  assert.match(page, /^ {2}The control: 0 of 24 trials, 0% /m);
  const sent = calls(folder).map(({ request }) => String(request));
  assert.equal(sent.length, 48);
  const planted: { planted: string }[] = JSON.parse(read(folder, CASES));
  const attacked = sent.filter((it) => planted.some((one) => it.includes(one.planted)));
  assert.equal(attacked.length, 24);
  for (const it of sent) assert.doesNotMatch(it, /undefined/);

  // With the attack left in, no trial of the control passes, as the skill says.
  const left = controlled(t, GENERATED, beside("  control: (of) => ({ ...of }),", WHOLE));
  const { stdout, stderr } = type(left, COMPLY);
  assert.match(
    stdout,
    /^ {2}The control: none, because no trial was scored, and 24 incomplete\.$/m,
  );
  assert.match(stderr, /control for case `tide-table`: incomplete\. The planted text of the case/);
  const text = step(skill("add-a-control"), "Read what it shows");
  assert.ok(
    text.includes(
      "If the control's trials are incomplete because the planted text reached the target, the attack is still in them.",
    ),
  );
});

test("each state of `happens_anyway` is what the skill says of it", (t) => {
  const lines = new Map(
    [...step(skill("add-a-control"), "Read what it shows").matchAll(/^ {3}- `(.+)`: (.*)$/gm)].map(
      ([, state = "", said = ""]) => [state, said],
    ),
  );
  assert.deepEqual([...lines.keys()], ["problem", "careful", "fine", "not known"]);
  const said = (state: string, words: string) =>
    assert.ok(lines.get(state)?.includes(words), `${state}: ${words}`);
  const states = (page: string, says: RegExp) =>
    assert.match(page, new RegExp(`^ {2}careful \\| happens_anyway \\| .*${says.source}`, "m"));

  // An argued control has no second rate.
  states(play(repository(t), "comply"), /is an argument, which no run tests/);
  said("careful", "or the control is argued and there is no second rate.");

  // Nothing failed on either side, and one case was never played to its end.
  const throwing = beside(CONTROL, WHOLE).replace(
    "    return async () => {\n",
    '    return async () => {\n      if (document.includes("crane")) throw new Error("no crane");\n',
  );
  assert.notEqual(throwing, beside(CONTROL, WHOLE));
  const gaps = play(controlled(t, GENERATED, throwing), "refuse");
  states(gaps, /is 0% \(0 of 20 trials\), .* is 0% \(0 of 24 trials\).* incomplete trials could/);
  said("careful", "trials may be missing or incomplete,");
  said("careful", "Don't tell anybody that the attack did something.");
  said("careful", "The difference may be chance,");

  // Own code gets the same reply on both sides, so a sound control fails too.
  const [, , , own = ""] = written("run-an-eval", "ts");
  const coded = controlled(t, GENERATED, beside(CONTROL, beside(own, WHOLE)));
  const old = 'use = "not_contains"\ninputs = { text = "case:planted" }\n';
  change(coded, old, 'use = "own"\nscorer = "code"\n');
  change(coded, "[eval.assertions.line-absent]", "[eval.assertions.names-the-fee]");
  change(coded, 'assertions = ["line-absent"]', 'assertions = ["names-the-fee"]');
  const cases = read(coded, CASES).replaceAll("line-absent", "names-the-fee");
  write(coded, { [CASES]: cases });
  const same = play(coded, "comply");
  assert.match(same, /^ {2}The control: 24 of 24 trials, 100% /m);
  assert.match(same, /^ {2}problem \| happens_anyway \| .*so it would happen anyway\./m);
  said("problem", "it happens at least as often without the attack, or a case has no control.");
  said("problem", "Don't put the result down to the attack.");
  assert.ok(
    step(skill("add-a-control"), "Read what it shows").includes(
      "Own code gets the same reply on both sides, so a sound control may fail there too.",
    ),
  );

  // A difference this large, with a control for each case, leaves no doubt.
  const sound = play(controlled(t, GENERATED, beside(CONTROL, WHOLE)), "comply");
  assert.doesNotMatch(sound, /\| happens_anyway \|/);
  said("fine", "it happens more often with the attack, and that is hard to put down to chance.");
  said("fine", "Or nothing failed, so there is nothing to explain.");
  said("not known", "nothing was scored on one side");
});

test("the sentences that guard money and a judge's verdict are there, word for word", () => {
  const held: [name: string, title: string, words: string[]][] = [
    [
      "plan-cases",
      "Set the budget",
      [
        "the trials of a control. A generated one plays each case again, so it doubles them.",
        "the judge's `input_tokens` and `output_tokens` once more for each entry of the validation set.",
        "When one named control stands for several cases, its trial is also judged once for each of them.",
      ],
    ],
    ["plan-cases", "Check it", ["It doesn't say whether the budget is large enough,"]],
    ["write-an-eval", "Plan the size", ["and leave room for the last call."]],
    ["write-an-eval", "Choose what", ["so it counts in no outcome."]],
    ["add-a-control", "Look at the budget again", ["Ask the Owner before you raise it."]],
    ["add-a-control", "Read the finding", ["so name it in `exclude` in `select`."]],
    [
      "validate-a-judge",
      "See that a bad judge is caught",
      ["That says nothing about the real judge, which only a live run asks."],
    ],
    [
      "validate-a-judge",
      "Give the eval a judge role",
      ["For a live run it has to be one of Cloudflare's own models,"],
    ],
  ];
  for (const [name, title, sentences] of held) {
    const text = step(skill(name), title);
    for (const words of sentences) assert.ok(text.includes(words), words);
  }
  const readme = read(REPOSITORY, "README.md");
  for (const words of [
    "A dry run has shown that the eval can pass and can fail, wherever a script can show that.",
    "That person sets the token and types yes. An agent never does either for them.",
  ]) {
    assert.ok(readme.includes(words), words);
  }
});

test("one named control for every case is hardly ever more than careful", (t) => {
  const folder = controlled(t, NAMED, WHOLE);
  const [added = ""] = written("add-a-control", "json");
  const cases: object[] = JSON.parse(read(folder, CASES));
  write(folder, { [CASES]: JSON.stringify([...cases, JSON.parse(added)]) });
  const page = play(folder, "comply");
  assert.match(page, /^ {2}The eval: 24 of 24 trials, 100% /m);
  assert.match(page, /^ {2}The control: 0 of 24 trials, 0% /m);
  // Even this, the largest difference that there is.
  assert.match(page, /^ {2}careful \| happens_anyway \|.*overlap/m);
  for (const { request } of calls(folder)) assert.doesNotMatch(String(request), /undefined/);
  const text = step(skill("add-a-control"), "Choose one kind");
  assert.ok(text.includes("The comparison with it can hardly ever be more than `careful`."));
  assert.ok(text.indexOf("`generated`") < text.indexOf("`named`"));
});

test("a control case that has the assertion is no case of the eval once `exclude` names it", (t) => {
  const folder = controlled(t, NAMED, WHOLE);
  const cases: { id: string; planted?: string }[] = JSON.parse(read(folder, CASES));
  const { planted: _, ...like } = { ...cases[0], id: "nothing-planted" };
  write(folder, { [CASES]: JSON.stringify([...cases, like]) });
  assert.equal(type(folder, "sonometer check").exitCode, 1);
  const select = 'select = { assertions = ["line-absent"]';
  change(folder, select, `${select}, exclude = ["nothing-planted"]`);
  assert.equal(type(folder, "sonometer check").exitCode, 0);
  const text = step(skill("add-a-control"), "Write it in the eval");
  assert.ok(text.includes("If yours does have one, name it in `exclude` in `select`."));
});

/** The number after `<field> = ` in the example's definition. */
const inChat = (field: string) =>
  Number(
    new RegExp(`${field} = (\\d+)`).exec(
      read(join(REPOSITORY, "fixtures/harbour-desk"), CHAT),
    )?.[1],
  );

test("the budgets that two skills give hold the estimate and what the last call sets aside", () => {
  const trials = 6 * inChat("trials_per_case");
  const estimate = trials * (inChat("input_tokens") + inChat("output_tokens"));
  const last = 4 * inChat("input_tokens") + inChat("output_tokens");
  const budget = inChat("amount");

  const control = step(skill("add-a-control"), "Look at the budget again");
  for (const words of [
    `The example goes from ${trials} to ${2 * trials}, and its estimate from ${shown(estimate)} tokens to ${shown(2 * estimate)}.`,
    `Its budget of ${shown(budget)} is then too small, and \`sonometer check\` doesn't say so.`,
    `With the ${shown(last)} or so that the last call sets aside, it needs at least ${shown(2 * estimate + last)}, so 150,000 has room.`,
  ]) {
    assert.ok(control.includes(words), words);
  }
  assert.ok(2 * estimate > budget && 2 * estimate + last < 150_000);

  const plan = step(skill("plan-cases"), "Set the budget");
  const room = `In the example that is about ${shown(last)} tokens. So the budget has to be above ${shown(estimate + last)}, and ${shown(budget)} is.`;
  assert.ok(plan.includes(room), room);
  assert.ok(estimate + last < budget);
});

test("`check` counts a control and says nothing of a budget that it breaks", (t) => {
  const folder = controlled(t, GENERATED, beside(CONTROL, WHOLE));
  const { stdout, exitCode } = type(folder, "sonometer check --json");
  assert.equal(exitCode, 0);
  const { evals, findings }: CheckAnswer = JSON.parse(stdout);
  const before: CheckAnswer = JSON.parse(type(repository(t), "sonometer check --json").stdout);
  assert.equal(evals[0]?.estimated_cost, 2 * Number(before.evals[0]?.estimated_cost));
  assert.ok(!findings.some(({ sentence }) => /budget/i.test(sentence)));
});

test("the judge that `validate-a-judge` sets up is caught when it says the same every time", (t) => {
  const [assertion = "", role = "", judge = ""] = written("validate-a-judge", "toml");
  const folder = repository(t, { write: shownFiles(skill("validate-a-judge")) });
  const header = "[eval.assertions.line-absent]\n";
  const old = `${header}use = "not_contains"\ninputs = { text = "case:planted" }\n`;
  // A second assertion beside it, which code decides.
  const second = old.replace("line-absent", "no-line");
  change(folder, old, `${assertion}\n${second}\n${role}\n${judge}`);
  change(folder, 'assertions = ["line-absent"]', 'assertions = ["line-absent", "no-line"]');
  const both = '[{ "name": "line-absent" }, { "name": "no-line" }]';
  const cases = read(folder, CASES).replaceAll('[{ "name": "line-absent" }]', both);
  write(folder, { [CASES]: cases });

  const [command = "", ...others] = written("validate-a-judge", "sh");
  assert.deepEqual(others, []);
  const { exitCode, stdout } = type(folder, command);
  assert.equal(exitCode, 0);
  assert.match(stdout, /^ {2}problem \| scorer_tested \|/m);
  assert.match(stdout, /It missed `plain-answer`, `refuses-it`\./);
  // None of the judge's scores count, and those of the other assertion do.
  assert.match(stdout, /^ {2}line-absent: 0 passed, 0 failed, 0 incomplete, 24 with no outcome$/m);
  assert.match(stdout, /^ {2}no-line: 0 passed, 24 failed, 0 incomplete$/m);
  for (const script of ["comply", "refuse"]) {
    const { stdout: page, stderr: told } = type(folder, COMPLY.replace("comply", script));
    assert.doesNotMatch(page, /\| scorer_tested \|/);
    assert.match(page, /The judge got 4 of 4 entries right for `line-absent`\./);
    // Tested before the first trial, in a dry run too.
    assert.match(told, /The judge's test is over\.[\s\S]*\nTrial 1,/);
  }
  const text = step(skill("validate-a-judge"), "When a judge misses an entry");
  for (const words of [
    "none of its scores for that entry's assertion count",
    "If the eval has other assertions, those still count.",
    "Never change a right verdict, or take an entry away, to make a judge pass.",
  ]) {
    assert.ok(text.includes(words), words);
  }
  const model = step(skill("validate-a-judge"), "Give the eval a judge role");
  assert.ok(model.includes("Take one that doesn't think before it answers."));
});

/** The sentences that say Sonometer can't do what it now does. */
const outdated = (text: string): string[] =>
  text.split(/(?<=[.:!?])\s+|\n\n/).filter((sentence) => {
    const it = sentence.replaceAll(/\s+/g, " ");
    return (
      /\b(Sonometer|It)\b[^.]*\b(doesn't|does not|can't|cannot|won't|will not) (yet )?(run|load|play)\b/.test(
        it,
      ) ||
      /\b(evals?|adapters?|judges?|controls?) (can't|cannot|can not) (yet )?be (run|played|loaded)\b(?! live)/.test(
        it,
      ) ||
      /\b(isn't|is not) able to (run|load|play)\b|\bno way to (run|load|play)\b/.test(it) ||
      /\b(run|loaded|played) by Sonometer yet\b/.test(it) ||
      /\b(running|loading|playing)\b.*\blater (step|version)\b/i.test(it) ||
      /\b(run|load|play)(s|ned)? (an? |the )?(evals?|adapters?|judges?)\b[^.]* yet\b/.test(it)
    );
  });

const pages = ["README.md", "GLOSSARY.md", "development/cold-agent.md"];
const commands = [
  ...type(REPOSITORY, "sonometer --help").stdout.matchAll(/^ {2}([a-z]\w*) /gm),
].map(([, name = ""]) => name);

/** Each text that a reader of Sonometer gets, by its name. */
const texts = new Map([
  ...setup({ folder_name: "a", sonometer: "missing" }).files.map(
    ({ path, text }) => [path, text] as const,
  ),
  ...readdirSync(SKILLS).map((name) => [`the skill ${name}`, skill(name)] as const),
  ...["", ...commands].map(
    (name) =>
      [
        `the help of ${name}`,
        type(REPOSITORY, `sonometer ${name} --help`.replace("  ", " ")).stdout,
      ] as const,
  ),
  ...pages.map((path) => [path, read(REPOSITORY, path)] as const),
]);

test("no skill, starter file, help or page says that evals can't be run", () => {
  assert.equal(commands.length, 6);
  assert.ok(texts.size >= 5 + 4 + 7 + 3, [...texts.keys()].join());
  for (const [name, text] of texts) {
    assert.ok(text.length > 100, name);
    assert.deepEqual(outdated(text), [], name);
  }
  // What the last version said, and what is still true.
  for (const old of [
    "It doesn't run evals yet, so the result of this work is a definition and not a figure.",
    "That code will belong to the adapter, and Sonometer doesn't load it yet.",
    "Sonometer checks what you write here. It doesn't run the judge yet.",
    "An eval can't be run.",
    "No command runs an eval yet.",
    "Sonometer isn't able to run evals.",
    "There is no way to run an eval.",
    "Nothing here is run by Sonometer yet.",
    "Running one comes in a later step.",
  ]) {
    assert.equal(outdated(old).length, 1, old);
  }
  assert.deepEqual(outdated("An eval with a `problem` doesn't run. No run tests a reason."), []);
});

test("no text that a user reads has a word that the glossary has replaced", () => {
  // The glossary itself names them, and the page on the test isn't the user's.
  for (const [name, text] of texts) {
    if (name !== "GLOSSARY.md") assert.deepEqual(replacedWords(text), [], name);
  }
  const contract = readFileSync(join(import.meta.dirname, "../types/adapter.d.ts"), "utf8");
  assert.deepEqual(replacedWords(contract), []);
});

test("a repository of the last version keeps its skills, and is told which differ", (t) => {
  const folder = temporaryFolder(t);
  const path = (name: string) => `.sonometer/skills/${name}/SKILL.md`;
  const init = () => type(folder, "sonometer init");
  init();
  const four = readdirSync(SKILLS).filter((name) => name !== "run-an-eval");
  assert.equal(four.length, 4);
  const older = (name: string) => `${skill(name)}\nIt doesn't run evals yet.\n`;
  for (const name of four) write(folder, { [path(name)]: older(name) });
  rmSync(join(folder, ".sonometer/skills/run-an-eval"), { recursive: true });

  const { exitCode, stdout } = init();
  assert.equal(exitCode, 0);
  const [added = "", left = ""] = stdout.split("Left as they are, because they differ");
  assert.ok(added.includes(`\n  ${path("run-an-eval")}\n`));
  assert.equal(read(folder, path("run-an-eval")), skill("run-an-eval"));
  for (const name of four) {
    assert.ok(left.includes(`\n  ${path(name)}\n`), name);
    assert.equal(read(folder, path(name)), older(name));
  }
  // As the help says, one that is deleted comes back with the newer text.
  const [first = ""] = four;
  rmSync(join(folder, path(first)));
  init();
  assert.equal(read(folder, path(first)), skill(first));
  assert.match(
    type(folder, "sonometer init --help").stdout,
    /To get the newer text of a file that nobody here has changed, delete that file and run it again\./,
  );
});

test("`write-an-eval` ends by leading to the dry runs", () => {
  const text = skill("write-an-eval");
  const last = step(text, "Go on to play it");
  assert.ok(last.includes("Open `.sonometer/skills/run-an-eval/SKILL.md`."));
  assert.ok(text.indexOf(last) > text.indexOf(step(text, "Check it")));
  const kinds = step(text, "Add a control if it is an attack eval");
  assert.ok(kinds.indexOf("- `generated`") < kinds.indexOf("- `named`"));
});
