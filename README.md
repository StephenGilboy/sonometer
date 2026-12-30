# Sonometer

Sonometer helps people and agents build, run and read evals of AI models, so that each eval is reliable, understandable, transparent and trustworthy.

A repository adds Sonometer as a package and keeps its eval definitions in a `.sonometer/` folder. Sonometer reads them and says, in plain sentences, what is wrong, what to be careful about and what can't be known yet.

**It checks evals, rehearses them and runs them.** Six commands work. Only `sonometer run --live` calls a model, uses the network or costs anything, and it asks a person first. It has been tested against a stand-in, and no real model has answered it yet:

| Command | What it does |
| --- | --- |
| `sonometer init` | Sets up `.sonometer/` in a repository, with skills that tell an agent how to write an eval and how to run it |
| `sonometer list` | Shows the building blocks an eval can use |
| `sonometer plan` | Says how much a number of cases and trials can tell you |
| `sonometer check` | Finds what is wrong with your evals before you spend money on them, and says how each stands by its live runs |
| `sonometer run <eval> --dry` | Plays an eval with a script in place of the model, and shows whether it can pass and fail |
| `sonometer run <eval> --live` | Asks real models at Cloudflare, once a person has read what it could cost and typed yes |
| `sonometer report <eval>` | Says what a run of an eval found, and how much weight it can bear |

**Before a live run,** `sonometer run --live` sees to it that all of this is true:

- `sonometer check` finds no problem in the eval.
- Its models are Cloudflare's own, whose names start with `@cf/`. Sonometer can call no others yet.
- `CLOUDFLARE_ACCOUNT_ID` and `CLOUDFLARE_API_TOKEN` are set, and it runs in a terminal and not in continuous integration.
- Somebody has read there what the run could cost, and typed yes.

It can't see the rest, so a person makes sure of it:

- A dry run has shown that the eval can pass and can fail, wherever a script can show that.
- The budget has room for the last call, and the prices in `.sonometer/sonometer.toml` were read that day.
- A person has read the adapter, because its code runs beside their token.
- That person sets the token and types yes. An agent never does either for them.

`sonometer run --help` says the rest, such as why a model that thinks may spend more than its budget.

A private store for results and a page to read them on come in later steps.

## Try it

Sonometer isn't published anywhere, so you make the file to install yourself. In a clone of this repository:

```sh
node scripts/pack.mjs <folder>
```

This builds Sonometer and writes `sonometer-0.0.0.tgz` into the folder. If a tool is missing, it says which and how to get it. Then, in your own repository, with Node 26 or newer:

```sh
npm install --save-dev <folder>/sonometer-0.0.0.tgz
node_modules/.bin/sonometer init
node_modules/.bin/sonometer check
```

`pnpm add --save-dev` installs it too. Neither needs a network. Everything is in the file, with the notices of the code in it that other people wrote.

## Read on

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

Whatever `sonometer init` writes into your repository is yours to use for anything, under [MIT No Attribution](LICENSE-CONTENT). Your evals are your own.
