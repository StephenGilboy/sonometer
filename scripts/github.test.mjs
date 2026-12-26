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

test("the workflow and its job hold nothing that could skip or excuse the check", () => {
  /** @param {string} text @param {RegExp} key */
  const keys = (text, key) => [...text.matchAll(key)].map(([, name]) => name);
  assert.deepEqual(keys(workflow, /^([\w-]+):/gm), ["name", "on", "permissions", "jobs"]);
  assert.deepEqual(keys(block("jobs"), /^ {4}([\w-]+):/gm), [
    "runs-on",
    "timeout-minutes",
    "steps",
  ]);
  assert.doesNotMatch(workflow, /\b(if|continue-on-error|shell):/);
});

test("the workflow's token can only read the repository's contents", () => {
  assert.equal(block("permissions"), "\n  contents: read");
  assert.equal(workflow.match(/permissions:/g)?.length, 1);
  assert.doesNotMatch(workflow, /secrets\./);
  assert.match(workflow, /persist-credentials: false/);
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

/** @type {{ target: string, conditions: unknown, enforcement: string, bypass_actors: unknown[], rules: { type: string, parameters?: any }[] }} */
const ruleset = JSON.parse(read("development/github/main-ruleset.json"));

test("the rules for main require the check that the workflow runs", () => {
  const jobs = [...block("jobs").matchAll(/^ {2}(\S+):$/gm)].map(([, name]) => name);
  assert.deepEqual(jobs, ["check"]);
  const rule = ruleset.rules.find(({ type }) => type === "required_status_checks");
  assert.deepEqual(rule?.parameters.required_status_checks, [
    { context: jobs[0], integration_id: 15368 },
  ]);
});

test("the rules cover main, bind everyone, allow only squash merges and need no approval", () => {
  assert.equal(ruleset.target, "branch");
  assert.deepEqual(ruleset.conditions, {
    ref_name: { include: ["~DEFAULT_BRANCH"], exclude: [] },
  });
  assert.equal(ruleset.enforcement, "active");
  assert.deepEqual(ruleset.bypass_actors, []);
  assert.deepEqual(
    ruleset.rules.map(({ type }) => type),
    [
      "deletion",
      "non_fast_forward",
      "required_linear_history",
      "pull_request",
      "required_status_checks",
    ],
  );
  const rule = ruleset.rules.find(({ type }) => type === "pull_request");
  assert.deepEqual(rule?.parameters.allowed_merge_methods, ["squash"]);
  assert.equal(rule?.parameters.required_approving_review_count, 0);
});
