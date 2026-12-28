# The fields of a project file

A project file is TOML, in `.sonometer/projects/`. The file of the project `the-chat` is `.sonometer/projects/the-chat.toml`. These are all the fields that Sonometer knows, and `sonometer check` refuses any other.

**Needed** says when to write a field. "No" means that you may leave it out. "Only with" means that it is refused anywhere else.

In a header, `<name>` is the name of an assertion, and `<role>` is `target`, `attacker` or `judge`. Two tables are not here, because their names are not fixed:

- **`parameters`:** you choose each name. Its value is text in quotes.
- **`inputs`:** `sonometer list` shows the names that an assertion of the catalogue takes. With `model_graded`, they are the names that stand in braces in its `question`, so a question that holds `{planted}` needs `planted`. With `own`, you choose them. Each value says where to find the input, such as `case:planted` for that field of the case. The `reference` of `cost` may also be `value:` and the id of a case.

{tables}
