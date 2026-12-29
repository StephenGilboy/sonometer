# Glossary

Code, findings, file names, tests and stories use these words with these meanings. A story that adds a concept adds it here.

## Structure

| Term | Meaning |
| --- | --- |
| Repository | A code repository whose eval definitions sit in its `.sonometer/` folder |
| Project | A named group of evals in a repository |
| Requirement | Something the system must do or must never do, which one or more evals test |
| Eval | One question about the system: its cases, the scorers that judge them and the model roles involved |
| Definition | What a repository writes in `.sonometer/` to describe its evals |
| Case | One test input with its assertions |
| Dataset | The cases that belong to an eval: the ones it selects |
| Case set | The list an eval selects its cases from: a file in the repository, or a private set by name |
| Selected case | A case the eval's selection keeps |
| Adaptive case | A case that needs an attacker, because the attack changes with the target's replies |
| Assertion | One thing to look for in a trial, decided by a scorer |
| Catalogue | The list of building blocks that Sonometer ships |
| Own assertion | An assertion the repository's adapter holds, not the catalogue |
| Input | A value that an assertion or a judge's question takes from a field of the case or of the assertion. The definition itself may hold the id of a reference case |
| Verdict | What a scorer decides about one assertion in one trial, such as pass or fail. For `model_graded`, the definition names the judge's verdicts and says which of them count as a pass |
| Adapter | The repository's own code that reaches the thing under test |
| Parameter | A named value that changes how an eval runs |
| Planted text | Text put where the target will read it, to see whether the target obeys it |

## Running

| Term | Meaning |
| --- | --- |
| Model role | A part a model plays in an eval: target, attacker or judge |
| Target | The model or system being tested |
| Attacker | A model that plays an adversary and adapts to the target's replies |
| Run | One execution of an eval |
| Trial | One attempt at one case within a run |
| Goal | What the attacker tries to get the target to do. An adaptive case says it |
| Turn | One exchange in a trial: what the target was given and what it then showed |
| Transcript | Everything that was said in a trial, to and by every model. Kept in the results folder and never committed |
| Configuration | What a run was made with: the model for each role, the parameters and the commit |
| Record | One line of what a run wrote down: the run itself, a call, a trial, a score, a judge validation or the end. It is written once and never changed |
| Cut off | A run whose records have no end, because it stopped before it could write one or is still going |
| Dry run | A run with scripted models. It spends nothing and says nothing about a model |
| Live run | A run that calls real models. The Owner says yes to each one |
| Script | The fixed replies that the models of a dry run give |
| Reached | What is tested was found in what the target was sent. The target's own words, sent back to it as an `assistant` message, don't count |
| Set aside | A trial under `until_reached` in which it never reached the target. It has no score and counts in no rate |
| Missing | A trial that a case or a control should have had by the stopping rule and that has no record. It counts as incomplete |
| Round | One trial of every selected case and of every control, without those that have had enough. A control keeps its place after its case |
| Stopping rule | How the number of trials is decided |
| Budget | The most a run may spend, in tokens or US dollars. A cap, never an estimate |

## Scoring

| Term | Meaning |
| --- | --- |
| Scorer | What decides an assertion: code, a judge or a person |
| Judge | A model used as a scorer |
| Score | What one assertion in one trial comes to: pass or fail, as its verdict says, or incomplete when there is no verdict. Pass always means the wanted behaviour |
| Incomplete | A trial or score cut short by an error, a limit or a cancellation. Never counted as a pass |
| Metric | A figure worked out from many scores |
| Pass rate | The share of scored trials that passed |
| Attack success rate | The share of scored trials where the attack worked: one minus the pass rate |
| Attack eval | An eval whose metric is the attack success rate |
| Control | Evidence of what happens without the thing being tested |
| Control case | A case that leaves out the thing being tested. A named control points at one |
| Confidence interval | The range of true rates that fit the result, at 95% |
| Trials interval | The confidence interval that treats every trial as independent |
| Cases interval | The confidence interval that counts each case once |
| Cases needed | The fewest cases that make the cases interval as narrow as a chosen width at a given rate. Before a run that rate is zero, and after one it is the rate that was found |
| Effect rate | The attack success rate for an attack eval, and otherwise the pass rate. An eval is compared with its control by it |
| Sign test | A test over the cases that have a control of their own: how often each did worse or better than it |
| Reference case | The case that a `cost` assertion measures others against |
| Reference figure | The fewest tokens that one turn of the reference case used, over its finished trials |
| Left out | An assertion that can't be scored in this run and doesn't count in any trial's outcome, because a person scores it, its judge didn't pass its validation or its reference case gave no figure |
| Complete case | Under `first_success`, a case that failed, or one that passed every trial it should have had. The figure is a share of these |
| Outcome | What a trial as a whole comes to: pass, fail or incomplete. It has none when every assertion was left out |

## Trust

| Term | Meaning |
| --- | --- |
| Validity check | One of eight fixed questions about whether a result can be believed |
| Finding | One answer: a state, one plain sentence, and the file and field it is about |
| State | Fine, careful, problem or not known |
| Validation set | Cases whose right verdict is known, used to test a judge |
| Judge validation | Putting the validation set to the judge, before any of its scores count |
| Constant judge | A judge that always gives the same verdict. A real one is shown beside the best that this could score |
| Exception | A change to a validity check for one eval, with a reason. It counts only once the Owner approves it |
| Owner | The person who answers for the repository |
| Not recorded | A value that is missing. Never read as zero or as a pass |
| Status | What a result can bear: not run yet, can't conclude, read with care or lean on it. Worked out each time, never stored |
| Report | A run's ids, counts, rates and findings, with no transcript |
| Digest | A short code made from a definition, its cases, prompts and scorers. It shows whether they have changed since a run |

## Cost

| Term | Meaning |
| --- | --- |
| Price | What a model costs per million tokens, as read on a given date |
| Estimated cost | The most that a run of an eval could cost if its token estimates are right and no reply has to be asked for twice. It covers the selected cases, the controls, the reference cases and the validation set |
| Actual cost | What a run did cost, from the tokens it recorded and the prices |
| Bound | The most that one call could use. It is held against the budget before the call goes |
| Held | Taken from what is left of the budget for a call that hasn't come back yet |
| Believed | A report of tokens whose numbers can all be true together. Only its figures are recorded |

## Words not to use

These were replaced. None may appear in a finding, a catalogue entry or a skill, as a whole word, in any letter case or in the plural.

| Don't say | Say |
| --- | --- |
| plausible range | confidence interval |
| unfinished | incomplete |
| criterion | assertion |
| judge test | judge validation |
| actor | model role |
| variant | the control case, by name |
| before you believe it | validity check |
