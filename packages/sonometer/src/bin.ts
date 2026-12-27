#!/usr/bin/env node
// What `sonometer` runs. It imports nothing up here, because a file can't catch
// what its own imports throw. It is written for a Node as old as 12, so that
// Node can be named.

function stop(sentence: string) {
  // The exit code when there is no answer, as in `stopped.ts`.
  process.exitCode = 3;
  // Without this, a sentence that can't be written would change it to 1.
  process.stderr.on("error", () => {});
  process.stderr.write(sentence);
}

function damaged(error: unknown) {
  return import("./stopped.ts")
    .then(({ notLoaded }) => stop(notLoaded(error)))
    .catch(() => stop("Sonometer can't load its own files. Install Sonometer again.\n"));
}

// Without Temporal, the TOML parser calls every file a mistake.
if ("Temporal" in globalThis) {
  import("./cli.ts")
    .then(({ answered }) => {
      // An empty file loads without an error, and so do some that are cut short.
      if (!answered) throw new Error("dist/cli.js is not complete");
    })
    .catch(damaged);
} else {
  stop(`Sonometer needs Node 26 or newer, and this is Node ${process.versions.node}.\n`);
}
