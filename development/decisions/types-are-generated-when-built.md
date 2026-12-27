# Generated files are built, not committed

**Chosen.** The JSON Schema, the TypeScript types and the WebAssembly are made by the build and ignored by git. `pnpm verify` makes them from nothing each time. How the types are made is in `types-come-from-two-derives.md`. The field tables in the skills are no such file, as `field-tables-come-from-init.md` says.

**Why.** Committed copies go out of date and cause merge conflicts. Nobody reads them in a review.

**Would change it.** Someone needing the schema without building, which publishing would settle.
