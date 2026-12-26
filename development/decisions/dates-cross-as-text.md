# Dates cross to the core as text

**Chosen.** TypeScript turns a TOML date into the text `YYYY-MM-DD` before it calls the core. The core refuses text that isn't a real date in that form. A quoted date in a definition is therefore accepted too.

A TOML number that JSON can't hold, such as `nan` or `inf`, crosses as the text of that number, so the core reports a wrong type and never sees an empty value.

**Why.** The boundary is JSON, which has no dates.

**Would change it.** A field that needs a time as well as a day.
