#!/usr/bin/env node
import type { Command, Outcome } from "./command.ts";
import { list } from "./commands/list.ts";
import { plan } from "./commands/plan.ts";
import { version } from "./commands/version.ts";
import { escaped } from "./escape.ts";

const help: Command = {
  summary: "Print this list",
  run: () => ({ stdout: usage(), exitCode: 0 }),
};

const commands = new Map<string, Command>([
  ["plan", plan],
  ["list", list],
  ["--help", help],
  ["--version", version],
]);

function usage(): string {
  const width = Math.max(...[...commands.keys()].map((name) => name.length));
  const lines = [...commands].map(([name, { summary }]) => `  ${name.padEnd(width)}  ${summary}`);
  return `Usage: sonometer <command>\n\nCommands:\n${lines.join("\n")}\n`;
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
  return command.run(args);
}

const { stdout = "", stderr = "", exitCode } = main(process.argv.slice(2));
process.stdout.write(stdout);
process.stderr.write(stderr);
process.exitCode = exitCode;
