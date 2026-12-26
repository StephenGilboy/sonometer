# Generated files are built, not committed

**Chosen.** The JSON Schema, the TypeScript types, the WebAssembly and the field tables in the skills are made by the build and ignored by git. `pnpm verify` makes them from nothing each time.

**Why.** Committed copies go out of date and cause merge conflicts. Nobody reads them in a review.

**Would change it.** Someone needing the schema without building, which publishing would settle.
