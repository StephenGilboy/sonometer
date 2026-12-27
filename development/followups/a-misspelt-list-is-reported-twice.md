# A misspelt list is reported more than once

**For:** the next story that changes `requirements.toml` or project files in the core.

With `[[requirements]]` in `requirements.toml`, there is a problem on the unknown field, which is right. Every eval is also told that its requirement doesn't exist. In the same way, `[[evals]]` in a project file makes every exception for its evals say that the eval doesn't exist. A person is sent to correct ids that are right, and CORE-0002 promises one problem for each fault.

CORE-0004 already keeps quiet when the ids can't be told for another reason. The likely fix is that `requirements::ids` and `project::evals` give nothing in the cases where CORE-0007 says that a list is hidden. `requirements::all_ids` and `project::full_ids` already know them.
