import { readFileSync } from "node:fs";
import type { Command } from "../command.ts";
import { definitionFormat } from "../core.ts";

export const version: Command = {
  summary: "Print this version, and the definition format it reads",
  run: () => {
    const manifest = readFileSync(new URL("../../package.json", import.meta.url), "utf8");
    const line = `sonometer ${JSON.parse(manifest).version} (definition format ${definitionFormat()})`;
    return { stdout: `${line}\n`, exitCode: 0 };
  },
};
