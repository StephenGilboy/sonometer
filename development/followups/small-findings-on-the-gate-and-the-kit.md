# Small findings on the gate and the kit

**For:** whoever next changes `scripts/`. The first four change the gate, so Stephen merges that.

The last two reviews of CLI-0006 found these, in `development/reviews/CLI-0006-code-8.toml` and `CLI-0006-code-9.toml`. Each file has more on how it was tried. Nothing on `main` is known to be broken by them. But the second, third, fourth and fifth can each let a broken change pass.

- **`CARGO_HOME` that is set but empty.** cargo then uses `~/.cargo`, and the build doesn't replace that path. `pnpm verify` stops on it, but `node scripts/pack.mjs` alone would pack a WebAssembly with paths of the home folder. Use `||` in place of `??` in `verify.mjs`, `verify.test.mjs`, `pack.test.mjs` and `kit.test.mjs`.
- **A helper that only takes a type from `node:test`** is refused, and the advice is wrong for a helper. Imports with backticks, or with a comment before the name, are let through. A link that leads nowhere gives a stack trace.
- **The toolchain's folder in the build.** Only a machine with rustup's `rust-src` notices when the line that replaces it is gone. A test that reads the flags would hold all three replacements without a build.
- **Code that only a debug build for WebAssembly has** is no longer linted. Nobody ships it, but the notes on PLAT-0001 don't say so.
- **npm's settings for the whole machine.** The notes on CLI-0006 say that a test can't see them left in. It can, through a `PREFIX` that has an `etc/npmrc`.
- **A kit's folder that is itself a link** to an empty folder is accepted. The copying then stops after the build, with a message that doesn't say what to do.
