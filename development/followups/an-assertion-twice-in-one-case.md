# An assertion that is twice in one case

**For:** CLI-0008, the first story that fills in the inputs of an assertion.

A case may hold two entries with the same assertion name, such as two `line-absent` with different texts. `sonometer check` finds no problem in that. The records have room for one score of each assertion in a trial, so a run that fills in only the first entry would never look for the second text, and could pass.

CORE-0012 settled only the `reference` of a `cost`. When two entries name different reference cases, `schedule::about` gives nothing, so no run can start, and the estimated cost isn't recorded. No finding says so on the case. The sentence of `sonometer check` below the evals names it as one of the reasons.

Settle what two entries mean: a problem in the definition, or one score that needs both to pass. As a problem, it would also give the two reference cases a finding of their own.
