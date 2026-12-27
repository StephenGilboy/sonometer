#!/usr/bin/env node
import type { Command, Outcome } from "./command.ts";
import { check } from "./commands/check.ts";
import { init } from "./commands/init.ts";
import { list } from "./commands/list.ts";
import { plan } from "./commands/plan.ts";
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
  ["--help", help],
  ["--version", version],
]);

function usage(): string {
  const width = Math.max(...[...commands.keys()].map((name) => name.length));
  const lines = [...commands].map(([name, { summary }]) => `  ${name.padEnd(width)}  ${summary}`);
  return `Usage: sonometer <command>\n\nCommands:\n${lines.join("\n")}\n\n\`sonometer <command> --help\` says more about one command.\n`;
}

function main([name, ...args]: string[]): Outcome {
  // Without Temporal, the TOML parser calls every file a mistake.
  if (!("Temporal" in globalThis)) {
    const { node } = process.versions;
    return { stderr: `Sonometer needs Node 26 or newer, and this is Node ${node}.\n`, exitCode: 2 };
  }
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
  return command.run(args);
}

function outcome(args: string[]): Outcome {
  try {
    return main(args);
  } catch (error) {
    return stopped(error);
  }
}

const { stdout = "", stderr = "", exitCode } = outcome(process.argv.slice(2));
// Not `process.exit`, which would cut off what a slow pipe hasn't taken yet.
process.exitCode = exitCode;
process.stdout.on("error", (error) => {
  process.exitCode = NO_ANSWER;
  // Whoever closed the pipe, such as `head`, has seen enough.
  if ("code" in error && error.code === "EPIPE") return;
  process.stderr.write(`Sonometer couldn't print its answer: ${escaped(error.message)}.\n`);
});
// There is nowhere left to say that this failed.
process.stderr.on("error", () => {
  process.exitCode = NO_ANSWER;
});
process.stdout.write(stdout);
process.stderr.write(stderr);
