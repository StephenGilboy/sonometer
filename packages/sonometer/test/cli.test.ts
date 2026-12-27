import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { once } from "node:events";
import {
  appendFileSync,
  closeSync,
  cpSync,
  mkdtempSync,
  openSync,
  readFileSync,
  rmSync,
  symlinkSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { definitionFormat } from "../src/core.ts";
import { temporaryFolder, write } from "./repository.ts";
import { assertPlain } from "./terms.ts";

const PACKAGE = join(import.meta.dirname, "..");
const { version } = JSON.parse(readFileSync(join(PACKAGE, "package.json"), "utf8"));

/** Runs the built command, as someone who installed the package would. */
function sonometer(args: string[], folder = PACKAGE) {
  const result = spawnSync(process.execPath, [join(folder, "dist/cli.js"), ...args], {
    encoding: "utf8",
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

test("--version prints whatever format the core returns", (t) => {
  const folder = mkdtempSync(join(tmpdir(), "sonometer-"));
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  cpSync(join(PACKAGE, "package.json"), join(folder, "package.json"));
  for (const built of ["dist", "wasm"]) {
    cpSync(join(PACKAGE, built), join(folder, built), { recursive: true });
  }
  symlinkSync(join(PACKAGE, "node_modules"), join(folder, "node_modules"));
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
  for (const command of ["plan", "list", "check"])
    assert.match(stdout, new RegExp(`^  ${command} +\\S`, "m"));
  assert.equal(stderr, "");
  assert.match(stdout, /^`sonometer <command> --help` says more about one command\.$/m);
  assert.equal(sonometer(["--help", "--help"]).stdout, stdout);
  assert.match(sonometer(["--version", "--help"]).stdout, /^sonometer /);
});

test("--help after a command says what the command takes, and does nothing else", () => {
  const taken = {
    plan: ["--cases", "--trials", "--rate", "--width", "--json"],
    list: ["--json"],
    check: ["--json"],
  };
  for (const [command, args] of Object.entries(taken)) {
    const { exitCode, stdout, stderr } = sonometer([command, "--help"]);
    assert.deepEqual([exitCode, stderr], [0, ""]);
    assertPlain(stdout);
    const [summary = "", blank, usage] = stdout.split("\n");
    assert.ok(sonometer(["--help"]).stdout.includes(`${summary.slice(0, -1)}\n`));
    assert.deepEqual([blank, usage?.startsWith(`Usage: sonometer ${command} `)], ["", true]);
    assert.deepEqual(
      [...stdout.matchAll(/^ {2}(--\w+) +\S/gm)].map(([, arg]) => arg),
      args,
    );
    for (const code of [0, 2, 3]) assert.match(stdout, new RegExp(`^Exit code ${code}: `, "m"));
    // Wherever it stands, also beside something that is refused.
    for (const more of [
      ["--json", "--help"],
      ["--colour", "--help"],
      ["--help", "--json"],
    ]) {
      assert.deepEqual(sonometer([command, ...more]), { exitCode, stdout, stderr });
    }
    assert.deepEqual(sonometer([command, "--help=yes"]), {
      exitCode: 2,
      stdout: "",
      stderr: "--help takes no value.\n",
    });
  }
  assert.match(
    sonometer(["list", "--help"]).stdout,
    /own assertion that has a fault.*sonometer check/,
  );
  assert.match(
    sonometer(["check", "--help"]).stdout,
    /^Exit code 1: there is at least one problem/m,
  );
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
    const result = spawnSync(
      process.execPath,
      ["--import", without, join(PACKAGE, "dist/cli.js"), ...args],
      { cwd: folder, encoding: "utf8" },
    );
    assert.equal(result.status, 2);
    assert.equal(result.stdout, "");
    assert.equal(
      result.stderr,
      `Sonometer needs Node 26 or newer, and this is Node ${process.versions.node}.\n`,
    );
    assertPlain(result.stderr);
  }
});

const BUILT = join(PACKAGE, "dist/cli.js");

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
});

test("a folder that has gone is said to be one that can't be read", (t) => {
  for (const args of [["check"], ["check", "--json"], ["list"]]) {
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
