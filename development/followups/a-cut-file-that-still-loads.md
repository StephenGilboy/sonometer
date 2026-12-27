# A cut file that still loads

**For:** the next change to how `sonometer` reads files, such as in step 2.

Code review 2 of CLI-0006 found this. An install can leave a file of Sonometer's own cut short between two functions, for example when the disk is full. Such a file still loads, and what is missing is only noticed when it is needed.

- **With `dist/toml.js` or the parser's `extract.js` cut so,** `check` and `list` say that the person's own files are not valid TOML, and exit 2.
- **With `dist/places.js` cut so,** they say that `.sonometer` can't be opened.
- **With `dist/escape.js` cut inside its last line,** `check --json` prints `undefined`, with the right exit code.

None of these passes for fine. But the first two send somebody to correct a file that is sound.

**What would settle the first two.** A missing function is a `ReferenceError`, which no file of the person's can cause. `readToml` in `src/toml.ts` and `find` in `src/places.ts` throw it again instead of answering. `cli.ts` then says that this is a mistake in Sonometer, and exits 3. This was tried, and works for `toml.js` and `places.js`.
