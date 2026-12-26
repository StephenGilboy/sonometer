import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { REPOSITORY } from "./copy.mjs";

/** @param {string} file */
const read = (file) => readFileSync(join(REPOSITORY, file), "utf8");
const workflow = read(".github/workflows/check.yml");

/** @param {string} key a top-level key of the workflow */
function block(key) {
  const [, rest = ""] = workflow.split(new RegExp(`^${key}:`, "m"));
  return `${rest.split(/^\S/m)[0]}`.trimEnd();
}

test("the only workflow is the check", () => {
  assert.deepEqual(readdirSync(join(REPOSITORY, ".github/workflows")), ["check.yml"]);
});

test("the check runs on pull requests and on main, and on nothing else", () => {
  assert.equal(block("on"), "\n  pull_request:\n  push:\n    branches: [main]");
});

test("the workflow's token can only read the repository's contents", () => {
  assert.equal(block("permissions"), "\n  contents: read");
  assert.equal(workflow.match(/permissions:/g)?.length, 1);
  assert.doesNotMatch(workflow, /secrets\./);
});

test("every action is pinned by its full commit id", () => {
  const uses = workflow.match(/uses:.*/g) ?? [];
  assert.ok(uses.length > 0);
  for (const line of uses)
    assert.match(line, /^uses: [\w-]+\/[\w-]+@[0-9a-f]{40} # v\d+\.\d+\.\d+$/);
});

test("the last thing the check does is `pnpm verify`", () => {
  assert.match(workflow, /- run: pnpm verify\n$/);
});

test("the rules for main require the check that the workflow runs", () => {
  const jobs = [...block("jobs").matchAll(/^ {2}(\S+):$/gm)].map(([, name]) => name);
  assert.deepEqual(jobs, ["check"]);
  const { rules } = JSON.parse(read("development/github/main-ruleset.json"));
  /** @type {{ type: string, parameters?: any }[]} */
  const list = rules;
  const required = list.find(({ type }) => type === "required_status_checks")?.parameters;
  assert.deepEqual(
    required.required_status_checks.map((/** @type {any} */ { context }) => context),
    jobs,
  );
});
