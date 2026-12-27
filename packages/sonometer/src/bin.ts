#!/usr/bin/env node
// What `sonometer` runs. It loads the rest only once it has looked at Node, and
// here, because a file can't catch what its own imports throw.
import type { Outcome } from "./command.ts";
import { NO_ANSWER, notLoaded } from "./stopped.ts";

function stop({ stderr = "", exitCode }: Outcome) {
  process.exitCode = exitCode;
  process.stderr.write(stderr);
}

// Without Temporal, the TOML parser calls every file a mistake.
if ("Temporal" in globalThis) {
  await import("./cli.ts").catch((error) => stop(notLoaded(error)));
} else {
  const stderr = `Sonometer needs Node 26 or newer, and this is Node ${process.versions.node}.\n`;
  stop({ stderr, exitCode: NO_ANSWER });
}
