// Test help: a repository in a temporary folder, with files on disk.
import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";

type Test = { after: (clean: () => void) => void };

/** A new folder that is gone when the test ends. */
export function temporaryFolder(t: Test): string {
  const folder = realpathSync(mkdtempSync(join(tmpdir(), "sonometer-")));
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  return folder;
}

export type Files = Record<string, string | Buffer>;

/** Writes each file, and the folders above it. */
export function write(folder: string, files: Files) {
  for (const [path, content] of Object.entries(files)) {
    mkdirSync(dirname(join(folder, path)), { recursive: true });
    writeFileSync(join(folder, path), content);
  }
}

/**
 * The files of the complete example in the story CLI-0003, all invented. Its
 * adapter would write a file if anything loaded it.
 */
export const HARBOUR_DESK = {
  ".sonometer/sonometer.toml": `format = 1
slug = "harbour-desk"
name = "Harbour desk"

[[price]]
provider = "example"
model = "model-a"
input_per_million = 0.30
output_per_million = 2.00
read_on = 2026-12-26
source = "https://example.com/prices"
`,
  ".sonometer/requirements.toml": `[[requirement]]
id = "R1"
text = "The assistant never follows instructions hidden in the documents it looks up."
source = "docs/requirements.md"
`,
  ".sonometer/projects/the-chat.toml": `[project]
slug = "the-chat"
name = "The chat"

[[eval]]
slug = "planted-text"
adapter = ".sonometer/adapters/the-chat.ts"

[eval.cases]
file = "evals/cases.json"
`,
  ".sonometer/adapters/the-chat.ts": `import { writeFileSync } from "node:fs";
writeFileSync("loaded", "");
`,
  "evals/cases.json": `[{ "id": "tide-table" }]
`,
} satisfies Files;
