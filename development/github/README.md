# The rules for `main`

`main-ruleset.json` holds the rules that GitHub enforces on `main`, in the format GitHub imports. They block deleting `main` and force pushes. They require a linear history, a pull request, a squash merge, and a green `check` from GitHub Actions (integration 15368). No approval is required, and nobody can bypass them.

GitHub doesn't read this file by itself. Stephen imports it, because it changes the repository's settings.

## Import it

Do this only after `check` has run on `main`. Before that, every pull request would wait for a check that doesn't exist.

1. Open the repository's **Settings**, then **Rules**, then **Rulesets**.
2. Choose **New ruleset**, then **Import a ruleset**, and pick `main-ruleset.json`.
3. Read what it shows, and choose **Create**.

## Change it

Change this file in a pull request. After it merges, delete the old ruleset on the same page and import the new file, so that two never apply at once.
