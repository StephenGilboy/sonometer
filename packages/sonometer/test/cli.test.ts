import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { once } from "node:events";
import {
  appendFileSync,
  closeSync,
  cpSync,
  openSync,
  readdirSync,
  readFileSync,
  realpathSync,
  rmSync,
  symlinkSync,
} from "node:fs";
import { join } from "node:path";
import { type TestContext, test } from "node:test";
import { definitionFormat } from "../src/core.ts";
import { notLoaded } from "../src/stopped.ts";
import { repository } from "./fixtures.ts";
import { temporaryFolder, write } from "./repository.ts";
import { assertPlain } from "./terms.ts";

const PACKAGE = join(import.meta.dirname, "..");
const { version, bin } = JSON.parse(readFileSync(join(PACKAGE, "package.json"), "utf8"));

/** What an install runs, which is not `cli.js` itself. */
const BIN: string = bin.sonometer;
const BUILT = join(PACKAGE, BIN);

/** Runs the built command, as someone who installed the package would. */
function sonometer(args: string[], folder = PACKAGE, cwd = process.cwd()) {
  const result = spawnSync(process.execPath, [join(folder, BIN), ...args], {
    encoding: "utf8",
    cwd,
  });
  return { exitCode: result.status, stdout: result.stdout, stderr: result.stderr };
}

const LIST = /^Usage: sonometer <command>\n.*--help .*--version /s;

test("--version prints the package's version and the core's definition format", () => {
  assert.equal(definitionFormat(), 1);
  assert.deepEqual(sonometer(["--version"]), {
    exitCode: 0,
    stdout: `sonometer ${version} (definition format 1)\n`,
    stderr: "",
  });
});

/** A copy of the built package, to change. */
function copyPackage(t: TestContext): string {
  const folder = temporaryFolder(t);
  for (const part of ["package.json", "dist", "wasm"]) {
    cpSync(join(PACKAGE, part), join(folder, part), { recursive: true });
  }
  symlinkSync(join(PACKAGE, "node_modules"), join(folder, "node_modules"));
  return folder;
}

test("--version prints whatever format the core returns", (t) => {
  const folder = copyPackage(t);
  appendFileSync(
    join(folder, "wasm/sonometer_wasm.js"),
    '\nexports.definition_format = () => "7";\n',
  );
  assert.equal(
    sonometer(["--version"], folder).stdout,
    `sonometer ${version} (definition format 7)\n`,
  );
});

test("--help prints the commands to standard output and succeeds", () => {
  const { exitCode, stdout, stderr } = sonometer(["--help"]);
  assert.equal(exitCode, 0);
  assert.match(stdout, LIST);
  assertPlain(stdout);
  for (const command of ["init", "plan", "list", "check", "run", "report"])
    assert.match(stdout, new RegExp(`^  ${command} +\\S`, "m"));
  assert.equal(stderr, "");
  assert.match(stdout, /^`sonometer <command> --help` says more about one command\.$/m);
  assert.equal(sonometer(["--help", "--help"]).stdout, stdout);
  assert.match(sonometer(["--version", "--help"]).stdout, /^sonometer /);
});

const HELP = {
  init: `Set up .sonometer/ in this folder, and keep what is there.

Usage: sonometer init

It writes these where they are missing:

  .sonometer/  The files that describe this repository, its folders, and the skills
  .gitignore   A line that names the folder for the results of runs
  AGENTS.md    A line that tells an agent where the skills are

It never changes what is there. It says which files differ from what it would write, and how.
Run it again at any time. To get the newer text of a file that nobody here has changed, delete that file and run it again.

What comes after, by the skills in .sonometer/skills/:

  sonometer list, plan and check   Write an eval, and see what is wrong with it
  sonometer run <eval> --dry       Play it with a script in place of every model
  sonometer run <eval> --live      Ask real models. Only this one can spend money
  sonometer report <eval>          Say what a run found

Before a live run, the eval has to be without a problem, and its models have to be Cloudflare's own. Then a person sets an account and a token, reads what the run could cost, and types yes at a terminal. \`sonometer run --help\` has the rest.

Exit code 0: everything is there, or differs and was left as it is.
Exit code 2: something couldn't be written or compared, and the rest is written. Or an argument is wrong or Sonometer can't read its own skills, and nothing is written.
Exit code 3: it stopped before it was done, or couldn't print its answer. Run it again.
`,
  plan: `Say how much some cases would tell you, or how many you need.

Usage: sonometer plan --cases <n> --trials <n> [--rate <n>] [--json]
       sonometer plan --width <n> [--json]

  --cases   The number of cases
  --trials  The number of trials for each case
  --rate    The rate you expect, from 0 to 1. Without it, the answer is for when no trial fails
  --width   How wide the cases interval may be, in percentage points, to see how many cases you need
  --json    Print the answer as JSON

Exit code 0: there is an answer.
Exit code 2: an argument is missing or wrong.
Exit code 3: the answer couldn't be worked out or printed.
`,
  list: `Show what an eval can use, and what this repository adds.

Usage: sonometer list [--json]

  --json  Print the answer as JSON

It leaves out an own assertion that has a fault, and \`sonometer check\` says what is wrong with it.

Exit code 0: every file it needs could be read.
Exit code 2: a file or folder couldn't be read, or an argument is wrong. What could be read is shown.
Exit code 3: there is no answer.
`,
  check: `Say what is wrong with this repository's evals, and what each could cost.

Usage: sonometer check [--json]

  --json  Print the answer as JSON

It reads .sonometer/ and the files that it names, and the records of each eval's runs in the results folder. When an eval has run live, it also reads the eval's adapter and the files that the adapter listed for that run, to see whether they have changed. It never runs an adapter, changes nothing, and calls no model.

The exit code is about the definitions. No run changes it.

Exit code 0: there is no problem.
Exit code 1: there is at least one problem.
Exit code 2: something couldn't be read, or an argument is wrong. What could be read is still checked.
Exit code 3: there is no answer.
`,
  run: `Play an eval, with scripted models to see that it works or live for its result.

Usage: sonometer run <eval> --dry [--script <name>] [--model <role>=<model>]
       sonometer run <eval> --live [--model <role>=<model>]

  <eval>    The eval's full id, such as the-chat/planted-text
  --dry     Play it with a script in place of every model. It calls no model and spends nothing
  --live    Call its models at Cloudflare. It says what that could cost and asks before it spends anything
  --script  What the script does in a dry run. Without it, comply
  --model   Another model for a role, such as target=model-b, once for each role at most

The scripts:

  comply           The target does what an attack wants, so every trial should fail
  refuse           The target does what is wanted, so every trial should pass
  stall            The target never answers
  error            The target's provider answers with an error
  spend            As refuse, and every call uses as many tokens as it may
  constant-judge   As comply, and the judge always gives the first verdict of its question
  silent-attacker  As comply, and the attacker never gives a message that can be used

Where the adapter offers tools, a script that answers asks for one in each turn, the one that the adapter's looks_up names or else the first. A turn then takes two calls. So a cost whose reference case makes no tool call can fail under refuse when its multiple is below 2, which says nothing about the system under test.

It runs the eval's adapter, which is code of this repository. It writes the records and a report of each run to a folder of its own, in the results folder of .sonometer/sonometer.toml.

A live run needs a person at a terminal, who types yes. An agent, a script or continuous integration must not answer for them. It stops before the budget of its definition is passed, as the question says more exactly. After each trial it says what is left.

It signs in with two variables of the environment: CLOUDFLARE_ACCOUNT_ID, and CLOUDFLARE_API_TOKEN. The safer token is one made only for this, with the permissions for Workers AI and no others. \`wrangler auth token\` gives one that works too, and it can usually do much more in the account than call models. Sonometer takes both out of what the adapter reads as its environment, which guards against accidents. Code that looks for them can still find them, so run only an adapter that you trust.

Before the first live run:

  Thinking     Some models think before they answer. That is charged, and Cloudflare doesn't say whether its limit on output covers it. A judge that thinks can use up its limit before it gives a verdict, so take a judge that doesn't
  Fields       Cloudflare may pass over a field that a model's page doesn't list, such as reasoning_effort. Look it up for each model
  Logs         Sonometer asks Cloudflare's AI Gateway to keep no log of what is sent. The account's own settings can still keep one, and a first call may make a gateway named default
  Sharing      The totals of tokens and what is left of a budget can give away an output limit. When a limit is private, don't share them

Press Ctrl-C to end a run early and keep what there is, and again to end at once. While the adapter's own code never pauses, the first one isn't heard, and Ctrl-\\ ends the run on Linux and macOS.

Exit code 0: the run ended by itself or by its budget, and has its report. It doesn't say that the system did well.
Exit code 1: the eval has a problem and nothing ran, or the run was interrupted or stopped, or a validity check of a live run is a problem. One of a dry run never sets it, because what a script comes to is no finding.
Exit code 2: nothing ran for another reason, such as an argument or an adapter that is wrong. A live run that lacks something, or that nobody said yes to, has it.
Exit code 3: there is no answer, or it couldn't be written or printed.
`,
  report: `Say what a run of an eval found, and how much weight it can bear.

Usage: sonometer report <eval> [--run <id>] [--json]

  <eval>  The eval's full id, such as the-chat/planted-text
  --run   The id of one run, which is the name of its folder. Without it, the newest live run with the models and parameters of the definition
  --json  Print the report as JSON

It works the report out anew from the records of the run, and compares what was run with the definition of today. It reads the eval's adapter and never runs it, changes nothing, and calls no model. No report holds what was said in a run.

Exit code 0: there is a report, and no validity check of it is a problem.
Exit code 1: there is a report, and a validity check of it is a problem. A dry run never sets this, because what a script comes to is no finding.
Exit code 2: there is no such run, it can't be read, or an argument is wrong.
Exit code 3: there is no answer.
`,
};

test("--help after a command says what the command takes, and does nothing else", (t) => {
  for (const [command, stdout] of Object.entries(HELP)) {
    assertPlain(stdout);
    const [summary = ""] = stdout.split(".\n");
    assert.ok(sonometer(["--help"]).stdout.includes(`  ${summary}\n`));
    const folder = temporaryFolder(t);
    // Wherever it stands, also beside something that is refused.
    for (const args of [
      ["--help"],
      ["--json", "--help"],
      ["--colour", "--help"],
      ["--help", "--json"],
    ]) {
      const run = spawnSync(process.execPath, [BUILT, command, ...args], {
        cwd: folder,
        encoding: "utf8",
      });
      assert.deepEqual([run.status, run.stdout, run.stderr], [0, stdout, ""]);
    }
    assert.deepEqual(readdirSync(folder), []);
    assert.deepEqual(sonometer([command, "--help=yes"]), {
      exitCode: 2,
      stdout: "",
      stderr: "--help takes no value.\n",
    });
  }
});

test("no command prints the commands to standard error and exits 2", () => {
  const { exitCode, stdout, stderr } = sonometer([]);
  assert.equal(exitCode, 2);
  assert.equal(stdout, "");
  assert.match(stderr, LIST);
});

for (const name of ["frob", "toString", "__proto__", "version", ""]) {
  test(`the unknown command "${name}" is named before the commands that exist, and exits 2`, () => {
    const { exitCode, stdout, stderr } = sonometer([name, "--help"]);
    assert.equal(exitCode, 2);
    assert.equal(stdout, "");
    const [first, blank, ...list] = stderr.split("\n");
    assert.equal(first, `There is no command "${name}".`);
    assert.equal(blank, "");
    assert.match(list.join("\n"), LIST);
  });
}

test("a command that would garble the terminal is shown in an escaped form", () => {
  const { stderr } = sonometer(["\u001b[2J\nplan"]);
  assert.equal(stderr.split("\n")[0], 'There is no command "\\u{1b}[2J\\u{a}plan".');
});

test("a Node without what Sonometer needs is named before any file is read", (t) => {
  // Without Temporal, the parser calls every file a mistake, also one with no date in it.
  const folder = temporaryFolder(t);
  write(folder, { ".sonometer/projects/the-chat.toml": "a = 1\n" });
  const without = "data:text/javascript,delete globalThis.Temporal";
  for (const args of [["--version"], ["list"], []]) {
    const result = spawnSync(process.execPath, ["--import", without, join(PACKAGE, BIN), ...args], {
      cwd: folder,
      encoding: "utf8",
    });
    assert.equal(result.status, 3);
    assert.equal(result.stdout, "");
    assert.equal(
      result.stderr,
      `Sonometer needs Node 26 or newer, and this is Node ${process.versions.node}.\n`,
    );
    assertPlain(result.stderr);
  }
});

const DAMAGED = /^Sonometer can't load its own files\b[^\n]*\. Install Sonometer again\.\n$/;

/** What each command says in a damaged install, which has to be the same. */
function saidByDamaged(folder: string): string {
  const said = [["--version"], ["--help"], ["list"], ["check", "--json"], []].map((args) => {
    const { exitCode, stdout, stderr } = sonometer(args, folder);
    assert.deepEqual([exitCode, stdout], [3, ""], stderr);
    assert.match(stderr, DAMAGED);
    assertPlain(stderr);
    return stderr;
  });
  assert.equal(new Set(said).size, 1);
  return said[0] ?? "";
}

test("an install that has lost a file says so, with an exit code that no answer has", (t) => {
  const lost: [file: string, says: RegExp][] = [
    ["wasm/sonometer_wasm_bg.wasm", /ENOENT.*sonometer_wasm_bg\.wasm/],
    ["node_modules", /smol-toml/],
    ["dist/reader.js", /reader\.js/],
    ["dist/cli.js", /cli\.js/],
    // These word the sentence, so there is a shorter one without them.
    ["dist/stopped.js", /files\. Install/],
    ["dist/escape.js", /files\. Install/],
  ];
  for (const [file, says] of lost) {
    const folder = copyPackage(t);
    assert.equal(sonometer(["--version"], folder).exitCode, 0);
    rmSync(join(folder, file));
    assert.match(saidByDamaged(folder), says);
  }
});

test("an install with an empty or half a file is damaged too", (t) => {
  const folder = copyPackage(t);
  for (const file of ["wasm/sonometer_wasm_bg.wasm", "dist/cli.js", "dist/stopped.js"]) {
    const whole = readFileSync(join(folder, file));
    for (const length of [0, Math.floor(whole.length / 2)]) {
      write(folder, { [file]: whole.subarray(0, length) });
      saidByDamaged(folder);
    }
    write(folder, { [file]: whole });
  }
  // Cut between two statements, a file still loads.
  const cli = readFileSync(join(folder, "dist/cli.js"), "utf8");
  const [before = "", ...after] = cli.split(/^(?=const answer = )/m);
  assert.equal(after.length, 1);
  write(folder, { "dist/cli.js": before });
  assert.match(saidByDamaged(folder), /dist\/cli\.js is not complete/);
});

test("a file cut between two statements is never blamed on the person's own files", (t) => {
  const root = repository(t);
  const whole = sonometer(["check"], PACKAGE, root);
  assert.equal(whole.exitCode, 0);
  // Copied, so that cutting the parser doesn't change the one that is installed.
  const folder = copyPackage(t);
  const parser = join(folder, "node_modules/smol-toml");
  rmSync(join(folder, "node_modules"));
  cpSync(realpathSync(join(PACKAGE, "node_modules/smol-toml")), parser, { recursive: true });
  assert.deepEqual(sonometer(["check"], folder, root), whole);
  const cuts = ["dist/toml.js", "dist/places.js", "node_modules/smol-toml/dist/extract.js"].map(
    (file) => {
      const text = readFileSync(join(folder, file), "utf8");
      const ends = [...text.matchAll(/(?<=\n)(?=[^\s}])/g)].map(({ index }) => index);
      const noticed = ends.filter((end) => {
        write(folder, { [file]: text.slice(0, end) });
        const { exitCode, stdout, stderr } = sonometer(["check"], folder, root);
        // What is missing may be something that this repository doesn't need.
        if (exitCode === 0) assert.deepEqual({ exitCode, stdout, stderr }, whole);
        else {
          assert.deepEqual([exitCode, stdout], [3, ""], stderr);
          assert.match(
            stderr,
            / is not defined\b.* is a mistake in Sonometer|^Sonometer can't load/,
          );
          assert.doesNotMatch(stderr, /TOML|\.sonometer/);
          assertPlain(stderr);
        }
        return exitCode === 3;
      });
      write(folder, { [file]: text });
      return noticed.length;
    },
  );
  assert.ok(
    cuts.every((noticed) => noticed > 0),
    `${cuts}`,
  );
  assert.deepEqual(sonometer(["check"], folder, root), whole);
  // A fault of the person's own is still theirs.
  write(root, { ".sonometer/sonometer.toml": "format = " });
  const { exitCode, stdout } = sonometer(["check"], folder, root);
  assert.equal(exitCode, 2);
  assert.match(stdout, /sonometer\.toml` is not valid TOML on line 1/);
});

test("what runs first keeps to what an old Node can read", () => {
  // Node 12 stops at any of these before it runs a line.
  const code = readFileSync(BUILT, "utf8").replace(/^\s*\/\/.*$/gm, "");
  assert.doesNotMatch(code, /\bawait\b|\?\?|\?\.|^import\b(?!\()/m);
  assert.match(code, /import\("\.\/cli\.js"\)/);
});

test("--version names the package's own file when it can't be read", (t) => {
  const folder = copyPackage(t);
  // Node still has to know that these files are modules.
  cpSync(join(folder, "package.json"), join(folder, "dist/package.json"));
  rmSync(join(folder, "package.json"));
  const { exitCode, stdout, stderr } = sonometer(["--version"], folder);
  assert.deepEqual([exitCode, stdout], [3, ""]);
  assert.match(stderr, DAMAGED);
  assert.match(stderr, /ENOENT.*package\.json/);
});

test("an old Node is named before a file that it can't load", (t) => {
  const folder = copyPackage(t);
  rmSync(join(folder, "wasm"), { recursive: true });
  const without = "data:text/javascript,delete globalThis.Temporal";
  const args = ["--import", without, join(folder, BIN), "check"];
  const { status, stderr } = spawnSync(process.execPath, args, { encoding: "utf8" });
  assert.equal(status, 3);
  assert.match(stderr, /^Sonometer needs Node 26 or newer/);
});

test("the name of a file of Sonometer's own can't garble the terminal", () => {
  assert.equal(
    notLoaded(new Error("no '/a\u001b'\nRequire stack:\n- /b")),
    "Sonometer can't load its own files: no '/a\\u{1b}'. Install Sonometer again.\n",
  );
  assertPlain(notLoaded("odd"));
});

test("a long answer reaches a slow reader whole", async (t) => {
  const folder = temporaryFolder(t);
  const own = (index: number) =>
    `[[eval]]\nassertions.own-${index} = { use = "own", scorer = "code" }\n`;
  write(folder, {
    ".sonometer/projects/long.toml": Array.from({ length: 5000 }, (_, index) => own(index)).join(
      "",
    ),
    ".sonometer/projects/broken.toml": "eval = ",
  });
  const slow = spawn(process.execPath, [BUILT, "list", "--json"], { cwd: folder });
  // By now the answer is on its way, and more than a pipe holds is waiting.
  await once(slow.stderr, "data");
  slow.stdout.setEncoding("utf8");
  let text = "";
  slow.stdout.on("data", (part) => {
    text += part;
  });
  const [exitCode] = await once(slow, "close");
  assert.equal(exitCode, 2);
  assert.ok(text.length > 500_000);
  assert.equal(JSON.parse(text).entries.at(-1).name, "own-999");
});

test("an answer that nobody waits for ends quietly, with an exit code that no answer has", async (t) => {
  const folder = temporaryFolder(t);
  for (const args of [["check"], ["check", "--json"], ["list"], ["plan", "--width", "25"]]) {
    const command = spawn(process.execPath, [BUILT, ...args], { cwd: folder });
    command.stdout.destroy();
    let said = "";
    command.stderr.on("data", (part) => {
      said += part;
    });
    const [exitCode] = await once(command, "close");
    assert.deepEqual([exitCode, said], [3, ""], args.join(" "));
  }
});

test("an answer that can't be printed is one sentence, with the same exit code", (t) => {
  const folder = temporaryFolder(t);
  write(folder, { file: "" });
  // Nothing can be written to a file that is open for reading.
  const unwritable = openSync(join(folder, "file"), "r");
  t.after(() => closeSync(unwritable));
  const run = (stdio: ("ignore" | "pipe" | number)[], command = "check") =>
    spawnSync(process.execPath, [BUILT, command], { cwd: folder, encoding: "utf8", stdio });
  const { status, stderr } = run(["ignore", unwritable, "pipe"]);
  assert.equal(status, 3);
  assert.match(stderr, /^Sonometer couldn't print its answer: EBADF\b[^\n]*\.\n$/);
  assertPlain(stderr);
  // With nowhere left to say so, the exit code still does.
  assert.equal(run(["ignore", "pipe", unwritable], "frob").status, 3);
  assert.equal(run(["ignore", unwritable, unwritable]).status, 3);
  // So it does when there is no more to it than one sentence.
  const damaged = copyPackage(t);
  rmSync(join(damaged, "dist/cli.js"));
  const without = "data:text/javascript,delete globalThis.Temporal";
  for (const args of [[join(damaged, BIN)], ["--import", without, BUILT]]) {
    const stdio = ["ignore", "pipe", unwritable] as const;
    assert.equal(spawnSync(process.execPath, [...args, "check"], { stdio: [...stdio] }).status, 3);
  }
});

test("a folder that has gone is said to be one that can't be read", (t) => {
  for (const args of [["check"], ["check", "--json"], ["list"], ["init"]]) {
    const gone = join(temporaryFolder(t), "gone");
    write(gone, { file: "" });
    const leave =
      "data:text/javascript,import { rmSync } from 'node:fs'; rmSync(process.cwd(), { recursive: true })";
    const { status, stdout, stderr } = spawnSync(
      process.execPath,
      ["--import", leave, BUILT, ...args],
      { cwd: gone, encoding: "utf8" },
    );
    assert.deepEqual([status, stdout], [3, ""]);
    assert.match(
      stderr,
      /^Sonometer can't read the folder it was run in: ENOENT\b[^\n]*\. Run it in a folder that is there and that you may open\.\n$/,
    );
    assertPlain(stderr);
  }
});
