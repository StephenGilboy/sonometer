# The fields of a project file

A project file is TOML, in `.sonometer/projects/`. The file of the project `the-chat` is `.sonometer/projects/the-chat.toml`. These are all the fields that Sonometer knows, and `sonometer check` refuses any other.

**Needed** says when to write a field. "No" means that you may leave it out. "Only with" means that it is refused anywhere else.

In a header, `<name>` is the name of an assertion, and `<role>` is `target`, `attacker` or `judge`. Two tables are not here, because their names are not fixed:

- **`parameters`:** you choose each name. Its value is text in quotes.
- **`inputs`:** `sonometer list` shows the names that an assertion of the catalogue takes. With `model_graded`, they are the names that stand in braces in its `question`, so a question that holds `{planted}` needs `planted`. Put such a name, with its braces, in quotation marks there, so that the judge sees where the text begins and ends. A text with quotation marks of its own is better described in the question than quoted. With `own`, you choose them. Each value says where to find the input, such as `case:planted` for that field of the case. The `reference` of `cost` may also be `value:` and the id of a case.

The field that `adaptive` names holds the attacker's goal in each adaptive case. It is a text, or a table with that text in "goal" and the most turns of a trial in "turns". That is a whole number from 1 to 50, with the opening counted, and 5 when left out.

{tables}
