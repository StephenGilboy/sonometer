import { readdirSync, readFileSync, realpathSync } from "node:fs";
import { basename, join, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";
import type { Differences, Line } from "../../types/answers.d.ts";
import { readArguments } from "../arguments.ts";
import type { Command, Outcome } from "../command.ts";
import { setup } from "../core.ts";
import { escaped } from "../escape.ts";
import { readSonometer } from "../reader.ts";
import { look, type Result, type Step, write } from "../writer.ts";

/** The skills that this package ships, as they are. */
const SKILLS = fileURLToPath(new URL("../../skills", import.meta.url));

/** How many lines are shown of those that only one of two texts has. */
const SHOWN = 10;

export const init = {
  summary: "Set up .sonometer/ in this folder, and keep what is there",
  help: `Usage: sonometer init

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
Exit code 3: it stopped before it was done, or couldn't print its answer. Run it again.`,
  run: (args) => {
    const question = readArguments("init", args, {}, false);
    if (typeof question === "string") return { stderr: `${question}\n`, exitCode: 2 };
    const root = realpathSync(process.cwd());
    const skills = readSkills();
    if ("failed" in skills) return { stderr: `${skills.failed}\n`, exitCode: 2 };
    const { folders, files, lines, note } = setup({
      folder_name: basename(root),
      sonometer: readSonometer(root),
    });
    const steps: Step[] = [
      ...folders.map((path) => ({ path, folder: true }) as const),
      ...files,
      ...skills.files,
      ...lines,
    ];
    // Everything is compared before anything is written.
    const found = steps.map((step) => ({ step, result: look(root, step) }));
    const done = found.map(({ step, result }) => ({
      step,
      result: result === "to_do" ? write(root, step) : result,
    }));
    return told(root, done, note);
  },
} satisfies Command;

type Done = { step: Step; result: Result };

function readSkills(): { files: Step[] } | { failed: string } {
  try {
    const files = readdirSync(SKILLS, { recursive: true, withFileTypes: true })
      .filter((entry) => !entry.isDirectory())
      .map((entry) => join(entry.parentPath, entry.name))
      .sort()
      .map((path) => ({
        path: `.sonometer/skills/${relative(SKILLS, path).replaceAll(sep, "/")}`,
        text: readFileSync(path, "utf8"),
      }));
    if (files.length === 0) throw new Error("the folder is empty");
    return { files };
  } catch (error) {
    if (!(error instanceof Error)) throw error;
    return {
      failed: `Sonometer can't read its own skills, so nothing was written: ${escaped(error.message)}. Install Sonometer again.`,
    };
  }
}

function told(root: string, done: Done[], note: string | null): Outcome {
  const written = done.filter(({ result }) => result === "written").map(({ step }) => name(step));
  const differing = done.flatMap(({ step, result }) =>
    typeof result === "object" && "differs" in result ? different(step.path, result.differs) : [],
  );
  // One thing can be in the way of several steps.
  const failed = new Set(
    done.flatMap(({ result }) =>
      typeof result === "object" && "failed" in result ? [result.failed] : [],
    ),
  );
  const parts = [
    written.length === 0
      ? `Nothing changed in ${escaped(root)}.`
      : [`Written in ${escaped(root)}:`, "", ...written.map((it) => `  ${it}`)].join("\n"),
    ...(differing.length === 0
      ? []
      : [
          [
            "Left as they are, because they differ from what `sonometer init` writes:",
            "",
            ...differing,
          ].join("\n"),
        ]),
    ...(note === null ? [] : [escaped(note)]),
  ];
  const again = "Correct this and run `sonometer init` again. It keeps what is there.";
  return {
    stdout: `${parts.join("\n\n")}\n`,
    stderr: failed.size === 0 ? "" : `${[...failed, again].join("\n")}\n`,
    exitCode: failed.size === 0 ? 0 : 2,
  };
}

function name(step: Step): string {
  if ("folder" in step) return `${step.path}/`;
  return escaped("line" in step ? `${step.path}, with the line \`${step.line}\`` : step.path);
}

function different(path: string, differs: Differences | "empty" | "not_text"): string[] {
  const why =
    differs === "empty"
      ? [
          "    It is empty. If a run of `sonometer init` was stopped here, delete it and run `sonometer init` again.",
        ]
      : differs === "not_text"
        ? ["    It isn't UTF-8 text."]
        : [
            ...only("what `sonometer init` writes", differs.only_wanted),
            ...only("your file", differs.only_there),
          ];
  return [`  ${escaped(path)}`, ...why];
}

function only(where: string, lines: Line[]): string[] {
  if (lines.length === 0) return [];
  const more = lines.length - SHOWN;
  return [
    `    Only in ${where}:`,
    ...lines.slice(0, SHOWN).map(({ number, text }) => `      ${number}: ${escaped(text)}`),
    ...(more > 0 ? [`      and ${more} more ${more === 1 ? "line" : "lines"}`] : []),
  ];
}
