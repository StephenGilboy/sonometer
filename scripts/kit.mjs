// `node scripts/kit.mjs <folder>`: makes the repository that one session of the
// cold-agent test gets. It starts no session. `development/cold-agent.md` says
// how the test is run.
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, realpathSync, statSync } from "node:fs";
import { basename, dirname, join, relative, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { buildThen, copyKnown, pack } from "./pack.mjs";

/**
 * Why a kit can't go into this folder, if it can't.
 * @param {string} root of this repository
 * @param {string} folder
 * @returns {string | undefined}
 */
export function unfit(root, folder) {
  const target = resolve(folder);
  let there = target;
  while (!existsSync(there)) there = dirname(there);
  const real = join(realpathSync(there), relative(there, target));
  if (`${real}${sep}`.startsWith(`${realpathSync(root)}${sep}`)) {
    return "That folder is inside this repository, where a session could read the answers.";
  }
  if (!statSync(there).isDirectory()) return "There is a file in the way.";
  if (there === target && readdirSync(target).length > 0) {
    return "That folder isn't empty.";
  }
  return undefined;
}

/**
 * Makes the kit from what is built. Sonometer is installed from a file inside
 * the kit, so that nothing in it leads to this repository.
 * @param {string} root of this repository
 * @param {string} folder that is empty or not there yet
 */
export function kit(root, folder) {
  copyKnown(root, "fixtures/cold-agent", folder);
  const file = basename(pack(root, join(folder, "vendor")));
  /** @param {string} program @param {string[]} args */
  const run = (program, ...args) => execFileSync(program, args, { cwd: folder, stdio: "pipe" });
  run("npm", "install", "--save-dev", "--offline", "--no-audit", "--no-fund", `./vendor/${file}`);
  run(join(resolve(folder), "node_modules/.bin/sonometer"), "init");
}

if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const root = join(fileURLToPath(import.meta.url), "../..");
  const [folder, ...more] = process.argv.slice(2);
  const wrong =
    folder === undefined || folder.startsWith("-") || more.length > 0
      ? "Usage: node scripts/kit.mjs <empty folder outside this repository>"
      : unfit(root, folder);
  if (folder === undefined || wrong !== undefined) {
    console.error(wrong);
    process.exitCode = 2;
  } else {
    process.exitCode = buildThen(root, () => {
      kit(root, folder);
      return `The kit is in ${resolve(folder)}. development/cold-agent.md says what comes next.`;
    });
  }
}
