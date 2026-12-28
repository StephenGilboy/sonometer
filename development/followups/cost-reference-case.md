# Where a cost assertion's reference case comes from

**For:** CORE-0008 and CORE-0009.

Step 1 takes `cost`'s three inputs, `multiple`, `calls` and `reference`, from a field of the case or of the assertion. Existing case files may give the first two and hold the reference case somewhere else. Such an eval can't be defined until `reference` can be set in the definition itself, or the case file adds the field.

Decide it with the exact rule of `cost`. Nothing in step 1 waits for it.
