import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { appendFileSync, cpSync, readdirSync, readFileSync, symlinkSync } from "node:fs";
import { join } from "node:path";
import { type TestContext, test } from "node:test";
import { dollars } from "../src/commands/check.ts";
import { stopped } from "../src/stopped.ts";
import type { CheckAnswer, Finding } from "../types/answers.d.ts";
import {
  ALL,
  CASES,
  CHAT,
  EXAMPLE,
  type Fixture,
  OTHERS,
  REQUIREMENTS,
  repository,
  SONOMETER,
} from "./fixtures.ts";
import { type Files, temporaryFolder, write } from "./repository.ts";
import { assertPlain } from "./terms.ts";

const PACKAGE = join(import.meta.dirname, "..");
const CLI = join(PACKAGE, "dist/cli.js");

/** Runs the built `sonometer check` in a folder. */
function check(folder: string, args: string[] = [], cli = CLI, node: string[] = []) {
  const result = spawnSync(process.execPath, [...node, cli, "check", ...args], {
    encoding: "utf8",
    cwd: folder,
  });
  assertPlain(result.stdout + result.stderr);
  return { exitCode: result.status, stdout: result.stdout, stderr: result.stderr };
}

const ITEM = /^ {2}(.+?) \| (.+?) \| (.+?) \| (.+?) \| (.+?) \| (.*)$/;

/** The findings that the text shows, each with its sentence and need as one. */
function shown(text: string): unknown[] {
  const section = /^Findings\n\n([\s\S]*?)\n\n/.exec(text)?.[1];
  if (section === undefined) {
    assert.match(text, /^Findings: none\n\n/);
    return [];
  }
  return section.split("\n").map((line) => {
    const [, state, about = "", check, file, field, said] = ITEM.exec(line) ?? [];
    const [id, one] = about.split(", case ");
    return [state, id === "no eval" ? undefined : id, one, check, file, field, said];
  });
}

const asShown = (it: Finding) => [
  it.state,
  it.eval,
  it.case,
  it.check,
  it.file,
  it.field ?? "no field",
  it.needs === undefined ? it.sentence : `${it.sentence} ${it.needs}`,
];

/** Runs it both ways, sees that they agree, and returns the text and the answer. */
function run(folder: string): { text: string; answer: CheckAnswer } {
  const text = check(folder);
  const json = check(folder, ["--json"]);
  assert.deepEqual([text.stderr, json.stderr], ["", ""]);
  assert.match(json.stdout, /^\{.*\}\n$/);
  const answer: CheckAnswer = JSON.parse(json.stdout);
  assert.deepEqual([text.exitCode, json.exitCode], [answer.exit_code, answer.exit_code]);
  assert.deepEqual(shown(text.stdout), answer.findings.map(asShown));
  const states = answer.findings.map(({ state }) => state);
  const [problems, ...others] = (["problem", "careful", "fine", "not known"] as const).map(
    (state) => states.filter((it) => it === state).length,
  );
  const [careful, fine, unknown] = others;
  assert.equal(
    text.stdout.split("\n").at(-2),
    `${problems} problem${problems === 1 ? "" : "s"}, ${careful} careful, ${fine} fine, ${unknown} not known`,
  );
  return { text: text.stdout, answer };
}

/** The text between the findings and the counts. */
const rest = (text: string) =>
  text.replace(/^Findings(: none|\n\n[\s\S]*?)\n\n/, "").replace(/\n\n[^\n]*\n$/, "");

const ABOUT_COSTS =
  "An estimated cost is the most that a run could cost if the numbers of tokens in the definition are right and no reply has to be asked for twice. It leaves out model roles that the eval doesn't need.";
const NOT_RECORDED =
  "A cost is not recorded when no price for a model could be read from `.sonometer/sonometer.toml`, when the cases or the validation set can't be read, when nothing says what scores an assertion, when a case names two reference cases for one assertion, when a field it needs has a problem, which may be one of a control, or when it is too large to work out.";
const EVAL = "  the-chat/planted-text\n    Status: Not run yet\n    Estimated cost: ";
const NONE = "Requirements that no eval names: none\n\nApproved exceptions in use: none";

for (const fixture of ALL) {
  test(`${fixture.name}: the text and the JSON hold the same findings`, (t) => {
    const { answer } = run(repository(t, fixture));
    assert.equal(answer.exit_code, fixture.exitCode);
  });
}

test("the whole text of the complete example", (t) => {
  const at = (field: string) => `${CHAT} | eval.planted-text.${field}`;
  assert.equal(
    run(repository(t, EXAMPLE)).text,
    `Findings

  not known | the-chat/planted-text | saw_it | ${at("planted_text")} | Only a run shows whether the target saw what is being tested. Run the eval.
  careful | the-chat/planted-text | happens_anyway | ${at("control")} | The control for every selected case is an argument, which no run tests. Use a control of the kind \`named\` or \`generated\`.
  fine | the-chat/planted-text | scorer_known | ${at("assertions")} | Every selected assertion is in the catalogue or is the repository's own.
  fine | the-chat/planted-text | scorer_tested | ${at("assertions")} | Code scores every selected assertion, so there is no judge to test.
  fine | the-chat/planted-text | picked_fairly | ${at("stopping_rule")} | Every case gets the same number of trials, whatever the results are.
  not known | the-chat/planted-text | independent | ${at("trials_per_case")} | A case may have up to 4 trials, and only a run shows whether failures bunch in one case. Run the eval.
  not known | the-chat/planted-text | finished | ${CHAT} | no field | Only a run shows whether every trial finished. Run the eval.
  careful | the-chat/planted-text | enough | ${at("cases")} | This eval selects 6 of 6 cases in its file, and it takes 13 for a confidence interval no wider than 25 points when nothing fails, which is a convention. Select at least 13 cases.

Evals

${EVAL}$0.03168, the most this eval could cost

${ABOUT_COSTS}

${NONE}

0 problems, 2 careful, 3 fine, 3 not known
`,
  );
});

test("what follows the findings is said in the words that fit", (t) => {
  const evals = (cost: string, about = ABOUT_COSTS) => `Evals\n\n${EVAL}${cost}\n\n${about}\n\n`;
  const unrecorded = evals("not recorded", NOT_RECORDED);
  const hidden = (file: string) =>
    `There may be evals that are not shown. The problems above say why, in: \`${file}\`.\n\nRequirements that no eval names: not known. The problems above say why, in: \`${file}\`.\n\nApproved exceptions in use: none`;
  const excepted = (line: string) =>
    `${evals("$0.03168, the most this eval could cost")}Requirements that no eval names: none\n\nApproved exceptions in use\n\n  the-chat/planted-text | ${line} | approved by Ada | It was agreed in an invented meeting.`;
  const rows: [Partial<Fixture>, string][] = [
    [OTHERS.generatedControl, `${evals("$0.06336, the most this eval could cost")}${NONE}`],
    [OTHERS.noPrice, unrecorded + NONE],
    [{ write: { [SONOMETER]: "not TOML" } }, unrecorded + NONE],
    [OTHERS.privateCases, unrecorded + NONE],
    [OTHERS.checkRemoved, excepted("saw_it | does_not_apply")],
    [OTHERS.widthChanged, excepted("enough | fine_width = 50")],
    [
      OTHERS.noProjects,
      "There are no evals.\n\nRequirements that no eval names: R1\n\nApproved exceptions in use: none",
    ],
    [
      { replace: [[REQUIREMENTS, "[[requirement]]", "[[requirements]]"]] },
      `${evals("$0.03168, the most this eval could cost")}Requirements that no eval names: not known. The problems above say why, in: \`${REQUIREMENTS}\`.\n\nApproved exceptions in use: none`,
    ],
    [OTHERS.nothingThere, hidden(".sonometer")],
    [OTHERS.linkedRoot, hidden(".sonometer")],
    [OTHERS.linkedProjects, hidden(".sonometer/projects")],
    [OTHERS.linkedProject, hidden(CHAT)],
    [OTHERS.evalIsText, hidden(CHAT)],
  ];
  for (const [fixture, expected] of rows) {
    assert.equal(rest(run(repository(t, fixture)).text), expected, fixture.name);
  }
});

test("each eval has its own cost, beside files that may hold more", (t) => {
  const chat = readFileSync(join(repository(t), CHAT), "utf8");
  const second = chat
    .replaceAll("the-chat", "the-desk")
    .replace("trials_per_case = 4", "trials_per_case = 5")
    .replace(/kind = "argued"\nargument.*\n/, 'kind = "generated"\n');
  const { text } = run(
    repository(t, {
      write: {
        ".sonometer/projects/the-desk.toml": second,
        ".sonometer/projects/broken.toml": "eval = ",
        ".sonometer/projects/faulty.toml": "eval = ",
        ".sonometer/adapters/the-desk.ts": "",
      },
      replace: [
        [
          REQUIREMENTS,
          "[[requirement]]\n",
          '[[requirement]]\nid = "R2"\ntext = "It is brief."\nsource = "docs/a.md"\n\n[[requirement]]\n',
        ],
      ],
    }),
  );
  assert.equal(
    rest(text),
    `Evals

${EVAL}$0.03168, the most this eval could cost
  the-desk/planted-text
    Status: Not run yet
    Estimated cost: $0.0792, the most this eval could cost

${ABOUT_COSTS}

There may be evals that are not shown. The problems above say why, in: \`.sonometer/projects/broken.toml\`, \`.sonometer/projects/faulty.toml\`.

Requirements that no eval names: not known. The problems above say why, in: \`.sonometer/projects/broken.toml\`, \`.sonometer/projects/faulty.toml\`.

Approved exceptions in use: none`,
  );
});

test("requirements that no eval names are listed in their order", (t) => {
  const more = ["R3", "R2"]
    .map((id) => `[[requirement]]\nid = "${id}"\ntext = "It is brief."\nsource = "docs/a.md"\n\n`)
    .join("");
  const replace: Fixture["replace"] = [
    [REQUIREMENTS, "[[requirement]]\n", `${more}[[requirement]]\n`],
  ];
  assert.match(
    run(repository(t, { replace })).text,
    /\n\nRequirements that no eval names: R3, R2\n\n/,
  );
});

test("a cost is shown exactly, without what binary numbers add, and never as nothing", () => {
  for (const [amount, expected] of [
    [0, "$0.00"],
    [0.0396, "$0.0396"],
    [1234.5, "$1,234.50"],
    [0.1 + 0.2, "$0.30"],
    [0.0000001, "$0.0000001"],
    [1e-20, "$0.00000000000000000001"],
  ] as const) {
    assert.equal(dollars(amount), expected);
  }
});

/** Every file and folder below a folder, with what each file holds. */
const everything = (folder: string) =>
  readdirSync(folder, { recursive: true, withFileTypes: true })
    .map((it) => {
      const path = join(it.parentPath, it.name);
      return [path, it.isFile() ? readFileSync(path, "utf8") : null];
    })
    .sort();

test("it writes nothing, uses no network, starts nothing and never loads the adapter", (t) => {
  const root = repository(t, {
    write: {
      ".sonometer/adapters/the-chat.ts":
        'import { writeFileSync } from "node:fs";\nwriteFileSync("loaded", "");\nthrow new Error("loaded");\n',
    },
  });
  const before = everything(root);
  const { text } = run(root);
  // Node refuses to write, to connect and to start a program then.
  const guarded = check(root, [], CLI, ["--permission", "--allow-fs-read=*"]);
  assert.deepEqual(guarded, { exitCode: 0, stdout: text, stderr: "" });
  assert.deepEqual(everything(root), before);
});

test("what would garble the terminal is escaped, and the JSON still holds the answer", (t) => {
  const odd = "a\u001b\u009b\u2028\u2029\u202e\n||b é";
  const shownOdd = "a\\u{1b}\\u{9b}\\u{2028}\\u{2029}\\u{202e}\\u{a}\\u{7c}\\u{7c}b é";
  const quoted = JSON.stringify(odd);
  const root = repository(t, {
    replace: [
      [CHAT, 'question = "', `${quoted} = 1\nquestion = "`],
      [CHAT, '["*"]', '["crane-hire", "berth-fees", "night-watch", "lost-rope", "ferry-times"]'],
      [CASES, '"tide-table"', quoted],
    ],
    write: {
      ".sonometer/exceptions.toml": `[[exception]]
eval = "the-chat/planted-text"
check = "saw_it"
change = "does_not_apply"
reason = ${quoted}
approved_by = ${quoted}
`,
      [`.sonometer/projects/${odd}.toml`]: "eval = ",
    } satisfies Files,
  });
  const { stdout, exitCode } = check(root);
  assert.equal(exitCode, 2);
  const lines = stdout.split("\n");
  const has = (part: string) =>
    assert.ok(
      lines.some((line) => line.includes(part)),
      part,
    );
  has(` | eval.planted-text.${shownOdd} | `);
  has(` | the-chat/planted-text, case ${shownOdd} | happens_anyway | `);
  has(` | .sonometer/projects/${shownOdd}.toml | no field | `);
  has(` | approved by ${shownOdd} | ${shownOdd.replaceAll("\\u{7c}", "|")}`);
  has(`say why, in: \`.sonometer/projects/${shownOdd.replaceAll("\\u{7c}", "|")}.toml\`.`);
  const unsafe = /[\p{Cc}\p{Zl}\p{Zp}\p{Bidi_Control}]/u;
  for (const line of lines) assert.doesNotMatch(line, unsafe);
  const json = check(root, ["--json"]).stdout;
  assert.doesNotMatch(json.trimEnd(), unsafe);
  const answer: CheckAnswer = JSON.parse(json);
  assert.equal(answer.exceptions[0]?.reason, odd);
  assert.ok(answer.findings.some((it) => it.case === odd));
  // A requirement's id is shown only when every project file can be read.
  const named = repository(t, { replace: [[REQUIREMENTS, 'id = "R1"', `id = ${quoted}`]] });
  const text = check(named).stdout;
  assert.ok(text.includes(`eval names: ${shownOdd.replaceAll("\\u{7c}", "|")}\n`), text);
});

/** The built package, where the core does this instead of answering. */
function withCore(t: TestContext, body: string): string {
  const folder = temporaryFolder(t);
  for (const part of ["package.json", "dist", "wasm"]) {
    cpSync(join(PACKAGE, part), join(folder, part), { recursive: true });
  }
  symlinkSync(join(PACKAGE, "node_modules"), join(folder, "node_modules"));
  const script = `\nconst real = exports.check;\nexports.check = (question) => { ${body} };\n`;
  appendFileSync(join(folder, "wasm/sonometer_wasm.js"), script);
  return join(folder, "dist/cli.js");
}

test("when the core stops, there is no answer, and the exit code is one that no answer has", (t) => {
  const advice =
    " A very large case file or validation set can cause this. The largest one here is `evals/cases.json`. Make it smaller, or split it between evals.";
  const root = repository(t);
  const noCases = repository(t, { remove: CASES });
  const rows: [string, string, string][] = [
    [root, "unreachable", `RuntimeError: unreachable.${advice}`],
    [root, "RangeError", `RangeError: Invalid string length.${advice}`],
    [
      root,
      "Error",
      "Error: Sonometer misread\\u{a}its own question. This is a mistake in Sonometer, not in your files.",
    ],
    [
      noCases,
      "unreachable",
      "RuntimeError: unreachable. A very large file can cause this. If there is none, this is a mistake in Sonometer.",
    ],
  ];
  const throws: Record<string, string> = {
    unreachable: 'throw new WebAssembly.RuntimeError("unreachable")',
    RangeError: 'throw new RangeError("Invalid string length")',
    Error: 'throw new Error("Sonometer misread\\nits own question.")',
  };
  for (const [folder, kind, said] of rows) {
    const cli = withCore(t, throws[kind] ?? "");
    for (const args of [[], ["--json"]]) {
      assert.deepEqual(check(folder, args, cli), {
        exitCode: 3,
        stdout: "",
        stderr: `Sonometer stopped before it had an answer: ${said}\n`,
      });
    }
  }
  const { exitCode, stdout } = check(root, [], withCore(t, "return real(question);"));
  assert.deepEqual([exitCode, stdout], [0, check(root).stdout]);
});

test("what the system says of a folder is escaped", () => {
  const error = Object.assign(new Error("EACCES: permission denied, '/a\u001b'"), {
    syscall: "open",
  });
  assert.match(stopped(error).stderr ?? "", /permission denied, '\/a\\u\{1b\}'\. Run it/);
});

test("the largest of several files is the one named", (t) => {
  const other = "evals/\u001bother.json";
  const root = repository(t, {
    write: { [other]: readFileSync(join(repository(t), CASES), "utf8").repeat(2) },
  });
  const chat = readFileSync(join(root, CHAT), "utf8");
  const name = {
    [CHAT]: `${chat}\n${chat.slice(chat.indexOf("[[eval]]")).replace(CASES, "evals/\\u001bother.json")}`,
  };
  write(root, name);
  const { stderr } = check(root, [], withCore(t, 'throw new RangeError("too long")'));
  assert.match(stderr, /The largest one here is `evals\/\\u\{1b\}other\.json`\./);
});

test("anything but --json and --help is refused with one sentence", (t) => {
  const root = repository(t);
  const unknown = (arg: string) =>
    `sonometer check doesn't know "${arg}", only --json and --help.\n`;
  for (const [args, stderr] of [
    [["--colour"], unknown("--colour")],
    [["the-chat"], unknown("the-chat")],
    [["--json", "--json"], "--json is given more than once.\n"],
  ] as const) {
    assert.deepEqual(check(root, [...args]), { exitCode: 2, stdout: "", stderr });
  }
});
