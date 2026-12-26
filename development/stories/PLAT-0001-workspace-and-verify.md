---
id: PLAT-0001
title: Workspace and pnpm verify
status: done
depends_on: []
paths:
  - package.json
  - pnpm-workspace.yaml
  - pnpm-lock.yaml
  - Cargo.toml
  - Cargo.lock
  - rust-toolchain.toml
  - clippy.toml
  - tsconfig.base.json
  - the settings files of the TypeScript linter and formatter, at the root
  - .gitignore
  - .github/**
  - development/github/**
  - scripts/**
  - crates/**
  - packages/**
---

# Workspace and `pnpm verify`

## Intent

A new session or a new person clones the repository, runs one command and knows whether everything works. Every later story is judged by that same command, on any machine and in continuous integration. It goes first, alone, because everything else stands on it.

## What to build

- `crates/sonometer-core`: the Rust rules. It depends on nothing that reads files, the network, the clock or the environment.
- `crates/sonometer-wasm`: the WebAssembly binding. Every function takes JSON text and returns JSON text.
- `packages/sonometer`: the TypeScript layer and the `sonometer` command, with the npm name `sonometer`, marked private.
- One real path through all three: `sonometer --version` prints the package's version and the definition format it reads, which is `1` and comes from the core.
- `src/cli.ts` picks a command by name. Each later command is a file in `src/commands/`.
- `pnpm verify`, which runs in this order and stops at the first failure, naming the step:
  1. Check the tools. Compare Node, pnpm, Rust and wasm-bindgen with the pinned versions, and refuse a shallow clone. Report every gap at once.
  2. Install from the lockfile, unchanged.
  3. Check formatting and lints, for Rust and TypeScript.
  4. Build the WebAssembly, then the package.
  5. Check TypeScript's types.
  6. Test Rust, then TypeScript.
- A GitHub workflow named `check` that runs `pnpm verify` on every pull request and on `main`.
- The rules for `main` as a file, `development/github/main-ruleset.json`, in GitHub's import format, with a short README. They block deletion and force pushes, and require a linear history, a pull request, a squash merge and a green `check`. No approvals and no bypass. Stephen imports the file after `check` has run on `main`.

Pinned versions: Node 26.14.0, pnpm 12.29.0, Rust 1.100.1 with rustfmt, clippy and the `wasm32-unknown-unknown` target, wasm-bindgen 0.2.130 for both the command and the crate, and TypeScript 7.0.2.

## Acceptance

1. From a clean, full clone with the pinned tools, `pnpm verify` exits 0 with no step before it, and leaves no change that git can see.
2. With another version of any of the four tools, it exits non-zero before installing anything, and says "You have <tool> <version>. This project needs <version>." followed by how to get it. Two wrong tools give two messages in one run.
3. In a shallow clone it exits non-zero, says so plainly and gives `git fetch --unshallow`.
4. Each pinned version is written in one place that people edit, and nowhere twice. Step 1 compares each command, wasm-bindgen's included, with its pin, and fails when it can't read one. Step 2 refuses a lockfile that holds another version.
5. It exits non-zero for each of these, tried one at a time: a failing Rust test, a failing TypeScript test, a type error, a formatting fault, `unwrap()` outside a test, an `unsafe` block, and a lockfile that doesn't match its manifest. `unwrap()` inside a test passes.
6. `sonometer --version` prints the format number that the core returns. The TypeScript holds no copy of it.
7. With no command, or an unknown one, `sonometer` prints the commands that exist to standard error and exits 2. `sonometer --help` prints them to standard output and exits 0.

## Security

- The workflow's token can only read the repository's contents. Every action is pinned by its full commit id. No trigger gives a pull request from a fork this repository's rights.
- Dependencies' install scripts do not run unless the repository names them.

## Notes

- The published layout matters from the start. Node doesn't strip types from files inside `node_modules`, so the package ships built JavaScript.
- Use Node's own test runner unless the plan shows a reason not to.
- Tests for lines 2 to 5 run the script's parts against made-up tool versions and small broken inputs. They must not run the whole of `pnpm verify` inside itself.
- With its default settings pnpm 12.29.0 installs missing dependencies before it runs any script, which would break line 2. `verifyDepsBeforeRun: false` in `pnpm-workspace.yaml` stops that. Prove line 2 once by hand with a real wrong version as well, and put the result in the notes.
- Rust downloads its toolchain when it first runs, so step 1 must report a missing toolchain rather than a wrong one.
- The workflow has to install the pinned tools and fetch the full history before it can call `pnpm verify`. That is setup, not a second gate.
- The builder proves line 1 in a new cloud session, not only in the one that wrote it, and puts the result in the notes.
- The plan needs current documentation for wasm-bindgen's Node targets, pnpm's install-script settings and GitHub's actions. Look them up.

Stephen merges this one, because it sets the gate and adds the workflow.

## Not here

Generated types (CLI-0001 has the first one worth generating). Dependency and secret scanners. A cache in continuous integration. A script for merging.
