# Small gaps in the gate

**For:** the next change that alters `pnpm verify` on purpose. Stephen merges it.

Code review 3 of PLAT-0001 found these. `development/reviews/PLAT-0001-code-3.toml` has each one in full. None happens with a file in the repository today.

- **Tests that never run.** A test in a file such as `test/faultTest.ts` or `test/fault.ts` is skipped, and nothing says so. Refuse a file that imports `node:test` and that step 6 would not run.
- **Names that must be accepted or refused.** Nothing tests that `src/latest.ts` is accepted, or that `test/fault_test.ts`, `test/fault.specs.ts` and `test/(a)/fault.test.ts` are refused.
- **Cargo settings that empty a step.** `CARGO_TARGET_…_RUNNER=true` makes `cargo test` pass over a failing test. Remove such variables, or say in the notes that cargo's settings are trusted.
- **The build that is packaged isn't linted.** clippy reads the debug build. Add `--release` to its WebAssembly run.
- **Files that step 5 doesn't check.** The notes on PLAT-0001 say that it checks them all. Name the exceptions: folders that start with a dot, `.min.js`, and a `.js` file beside a `.ts` file of the same name.
