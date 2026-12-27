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

The code is under the [Big Time Public License 2.0.2](LICENSE). It is source available, not open source: anyone can read it, but not every use is free.

- **Free:** any noncommercial use, such as personal projects and study. Use by charities, schools, public research bodies and governments counts as noncommercial.
- **Free:** small companies. That means fewer than 20 people, counting contractors, and under $1 million in revenue, both in the last tax year. It also means under $1 million in loans, investment and other funding over the last five. The amounts are in 2019 dollars and rise with inflation. A company counts together with any that control it, that it controls, or that share an owner in control, so a small subsidiary of a big company isn't free.
- **Paid:** every other company needs a commercial licence. One that outgrows the small-company limits has 128 days to get it.

**To ask for a commercial licence,** [open an issue](https://github.com/StephenGilboy/sonometer/issues/new) titled "Commercial licence". Issues are public, so leave out anything private. The licence promises fair terms. A company that asks in writing and gets no fair offer within 32 days may use Sonometer free.

This is a summary, and the [licence](LICENSE) is what counts. Documentation and artwork are under [CC BY-NC-SA 4.0](LICENSE-CONTENT), which allows no commercial use.

Whatever `sonometer init` writes into your repository will be yours to use for anything, under [MIT No Attribution](LICENSE-CONTENT). Your evals are your own.
