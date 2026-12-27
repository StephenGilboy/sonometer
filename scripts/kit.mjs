// `node scripts/kit.mjs <folder>`: makes the repository that one session of the
// cold-agent test gets. It starts no session. `development/cold-agent.md` says
// how the test is run.
import { execFileSync } from "node:child_process";
import {
  accessSync,
  constants,
  existsSync,
  lstatSync,
  readdirSync,
  realpathSync,
  rmSync,
  statSync,
} from "node:fs";
import { basename, dirname, join, relative, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { buildThen, copyKnown, pack } from "./pack.mjs";

/**
 * Why a kit can't go into this folder, if it can't. A session may look around,
 * so nothing near the kit may hold an answer.
 * @param {string} root of this repository
 * @param {string} folder
 * @returns {string | undefined}
 */
export function unfit(root, folder) {
  const target = resolve(folder);
  let there = target;
  try {
    while (!existsSync(there)) {
      const link = there;
      there = dirname(there);
      // A link that leads nowhere is there all the same.
      const inFolder = statSync(there, { throwIfNoEntry: false })?.isDirectory();
      if (inFolder && lstatSync(link, { throwIfNoEntry: false })) {
        return "There is a file in the way.";
      }
    }
    if (!statSync(there).isDirectory()) return "There is a file in the way.";
    accessSync(there, constants.R_OK | constants.W_OK | constants.X_OK);
    const real = join(realpathSync(there), relative(there, target));
    if (`${real}${sep}`.startsWith(`${realpathSync(root)}${sep}`)) {
      return "That folder is inside this repository, where a session could read the answers.";
    }
    if (there === target && readdirSync(target).length > 0) return "That folder isn't empty.";
    for (let above = real; above !== dirname(above); above = dirname(above)) {
      if (existsSync(join(above, ".git"))) {
        return `That folder is inside a git repository, ${above}, where a session could look around.`;
      }
    }
    const parent = dirname(real);
    if (existsSync(parent) && readdirSync(parent).some((name) => name !== basename(real))) {
      return "The folder above that one holds something else, such as another kit. Give each kit a folder above it that holds nothing else.";
    }
  } catch {
    return "That folder can't be opened, or nothing can be written there.";
  }
  return undefined;
}

/**
 * The environment without what a person has set for npm, which would change
 * what is made, or put it somewhere else.
 * @param {string} folder
 */
function withoutSettings(folder) {
  const env = Object.entries(process.env).filter(
    ([name]) => !/^(node_env$|npm_config_)/i.test(name),
  );
  return {
    ...Object.fromEntries(env),
    // Neither file is there. npm wants two different names.
    npm_config_userconfig: join(resolve(folder), "no-settings/user"),
    npm_config_globalconfig: join(resolve(folder), "no-settings/global"),
  };
}

/**
 * Makes the kit from what is built. Sonometer is installed from a file inside
 * the kit, so that nothing in it leads to this repository. When something goes
 * wrong, no half of a kit stays.
 * @param {string} root of this repository
 * @param {string} folder that is empty or not there yet
 */
export function kit(root, folder) {
  const wrong = unfit(root, folder);
  if (wrong !== undefined) throw new Error(wrong);
  const wasThere = existsSync(folder);
  try {
    copyKnown(root, "fixtures/cold-agent", folder);
    const file = basename(pack(root, join(folder, "vendor")));
    /** @param {string} program @param {string[]} args */
    const run = (program, ...args) =>
      execFileSync(program, args, { cwd: folder, env: withoutSettings(folder), stdio: "pipe" });
    run(
      "npm",
      ...["install", "--save-dev", "--offline", "--no-audit", "--no-fund"],
      // Otherwise a project above that has workspaces takes the package.
      ...["--workspaces=false", `./vendor/${file}`],
    );
    run(join(resolve(folder), "node_modules/.bin/sonometer"), "init");
  } catch (error) {
    // It was empty, so all that is in it now was put there here.
    const left = wasThere ? readdirSync(folder).map((name) => join(folder, name)) : [folder];
    for (const path of left) rmSync(path, { recursive: true, force: true });
    throw error;
  }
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
