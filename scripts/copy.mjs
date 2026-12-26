// Test help: a copy of the repository in a temporary folder, to break.
import { execFileSync } from "node:child_process";
import { cpSync, existsSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

export const REPOSITORY = dirname(dirname(fileURLToPath(import.meta.url)));

/**
 * @param {{ after: (clean: () => void) => void }} t the test, which removes the folder when it ends
 */
export function temporaryFolder(t) {
  const folder = mkdtempSync(join(tmpdir(), "sonometer-"));
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  return folder;
}

/**
 * Copies the files git knows or would add. It leaves out the tests in
 * `scripts/`, because they would make copies of their own without end.
 * @param {{ after: (clean: () => void) => void }} t
 */
export function copyRepository(t) {
  const folder = temporaryFolder(t);
  const list = ["ls-files", "--cached", "--others", "--exclude-standard", "-z"];
  const files = execFileSync("git", list, { cwd: REPOSITORY, encoding: "utf8" })
    .split("\0")
    .filter((file) => file !== "" && !/^scripts\/.*\.test\.mjs$/.test(file))
    .filter((file) => existsSync(join(REPOSITORY, file)));
  for (const file of files) cpSync(join(REPOSITORY, file), join(folder, file));
  return folder;
}
