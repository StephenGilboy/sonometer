import { setImmediate } from "node:timers/promises";
import type { Command, Outcome } from "./command.ts";
import { check } from "./commands/check.ts";
import { init } from "./commands/init.ts";
import { list } from "./commands/list.ts";
import { plan } from "./commands/plan.ts";
import { report } from "./commands/report.ts";
import { run } from "./commands/run.ts";
import { version } from "./commands/version.ts";
import { escaped } from "./escape.ts";
import { NO_ANSWER, stopped } from "./stopped.ts";

const help: Command = {
  summary: "Print this list",
  run: () => ({ stdout: usage(), exitCode: 0 }),
};

const commands = new Map<string, Command>([
  ["init", init],
  ["plan", plan],
  ["list", list],
  ["check", check],
  ["run", run],
  ["report", report],
  ["--help", help],
  ["--version", version],
]);

function usage(): string {
  const width = Math.max(...[...commands.keys()].map((name) => name.length));
  const lines = [...commands].map(([name, { summary }]) => `  ${name.padEnd(width)}  ${summary}`);
  return `Usage: sonometer <command>\n\nCommands:\n${lines.join("\n")}\n\n\`sonometer <command> --help\` says more about one command.\n`;
}

function main([name, ...args]: string[]): Outcome | Promise<Outcome> {
  if (name === undefined) return { stderr: usage(), exitCode: 2 };
  const command = commands.get(name);
  if (command === undefined) {
    return { stderr: `There is no command "${escaped(name)}".\n\n${usage()}`, exitCode: 2 };
  }
  const { summary, help } = command;
  // Wherever it stands, so that asking for help never does anything else.
  if (help !== undefined && args.includes("--help")) {
    return { stdout: `${summary}.\n\n${help}\n`, exitCode: 0 };
  }
  return command.run(args, (line) => void process.stderr.write(`${line}\n`));
}

function outcome(args: string[]): Outcome | Promise<Outcome> {
  try {
    return main(args);
  } catch (error) {
    return stopped(error);
  }
}

let hasFailed = false;
process.stdout.on("error", (error) => {
  hasFailed = true;
  process.exitCode = NO_ANSWER;
  // Whoever closed the pipe, such as `head`, has seen enough.
  if ("code" in error && error.code === "EPIPE") return;
  process.stderr.write(`Sonometer couldn't print its answer: ${escaped(error.message)}.\n`);
});
// There is nowhere left to say that this failed.
process.stderr.on("error", () => {
  hasFailed = true;
  process.exitCode = NO_ANSWER;
});

function print({ stdout = "", stderr = "", exitCode }: Outcome): Promise<unknown> {
  // Not `process.exit`, which would cut off what a slow pipe hasn't taken yet.
  process.exitCode = exitCode;
  const written = (stream: NodeJS.WriteStream, text: string) =>
    new Promise((resolve) => stream.write(text, resolve));
  return Promise.all([written(process.stdout, stdout), written(process.stderr, stderr)]);
}

/** An adapter may have left something running, which would keep the process open. */
async function printAndEnd(waited: Promise<Outcome>): Promise<void> {
  const outcome = await waited;
  await print(outcome);
  // Node tells of an output that failed only after that.
  await setImmediate();
  outcome.printed?.();
  const exitCode = hasFailed ? NO_ANSWER : outcome.exitCode;
  // An adapter may clean up in a listener of its own. This one comes last, so
  // that none of those changes the exit code.
  process.on("exit", () => {
    process.exitCode = exitCode;
  });
  process.exit(exitCode);
}

const answer = outcome(process.argv.slice(2));
if (answer instanceof Promise) void printAndEnd(answer);
else void print(answer);

/** The last line, so that `bin.ts` can tell that this whole file has run. */
export const answered = true;
