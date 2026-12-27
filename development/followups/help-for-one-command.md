# Help for one command

**For:** whoever next adds a command.

`sonometer --help` has one line for each command, and `sonometer list --help` is an unknown argument. So nothing tells somebody why their own assertion isn't in the list. `list` leaves out an own assertion that has a fault, and exits 0, because `sonometer check` reports the fault.

A `--help` for each command could say that, and what its arguments are. It belongs to every command at once, in `src/arguments.ts`. The review `CLI-0002-code-3.toml` found it.
