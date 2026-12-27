# Dates cross to the core as text

**Chosen.** TypeScript turns a TOML date into the text `YYYY-MM-DD` before it calls the core. The core refuses text that isn't a real date in that form. A quoted date in a definition is therefore accepted too.

A TOML number that JSON can't hold, `nan` or `inf`, crosses as the text TOML writes for it: `nan`, `inf` or `-inf`, in small letters. JavaScript would write `NaN` and `Infinity`. A field that holds a number then reports a wrong type, and nothing sees an empty value. A time, or a date with a time, crosses as its text too, with its offset and never with a time zone in brackets. A whole number too long for JavaScript crosses as the nearest one it has. `packages/sonometer/src/toml.ts` does all of this.

A field that holds any text can't tell these from text in quotes, and accepts them. `approved_by` in an exception is the one place where that would do harm, so there the core refuses what names nobody: a date, a time, `nan` and `inf`.

**Why.** The boundary is JSON, which has no dates.

**Would change it.** A field that needs a time as well as a day.
