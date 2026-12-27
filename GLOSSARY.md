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
| Input | A value that an assertion or a judge's question takes from a field of the case or of the assertion |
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
| Cases needed | The fewest cases that make the cases interval as narrow as a chosen width when nothing fails |

## Trust

| Term | Meaning |
| --- | --- |
| Validity check | One of eight fixed questions about whether a result can be believed |
| Finding | One answer: a state, one plain sentence, and the file and field it is about |
| State | Fine, careful, problem or not known |
| Validation set | Cases whose right verdict is known, used to test a judge |
| Exception | A change to a validity check for one eval, with a reason. It counts only once the Owner approves it |
| Owner | The person who answers for the repository |
| Not recorded | A value that is missing. Never read as zero or as a pass |

## Cost

| Term | Meaning |
| --- | --- |
| Price | What a model costs per million tokens, as read on a given date |
| Estimated cost | The most that the trials of an eval's selected cases could cost if its token estimates are right. Trials run only for a control are not in it |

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
