# Sonometer

Sonometer helps people and agents build, run and read evals of AI models, so that each eval is reliable, understandable, transparent and trustworthy.

A repository adds Sonometer as a package and keeps its eval definitions in a `.sonometer/` folder. Sonometer reads them and says, in plain sentences, what is wrong, what to be careful about and what can't be known yet.

**Nothing works yet.** Step 1 is planned and not built. When it is done, there will be four commands, and none of them calls a model or costs anything:

| Command | What it will do |
| --- | --- |
| `sonometer init` | Set up `.sonometer/` in a repository |
| `sonometer list` | Show the building blocks an eval can use |
| `sonometer plan` | Say how much a number of cases and trials can tell you |
| `sonometer check` | Find what is wrong with your evals before you spend money on them |

Running evals, a private store for results and a page to read them on come in later steps.

- [`AGENTS.md`](AGENTS.md) says how the work is done.
- [`development/backlog.md`](development/backlog.md) lists the stories and their order.
- [`GLOSSARY.md`](GLOSSARY.md) sets the words.

## Licence

Code is under the [PolyForm Noncommercial License 1.0.0](LICENSE). Documentation and artwork are under [CC BY-NC-SA 4.0](LICENSE-CONTENT). Commercial use needs a separate licence.
