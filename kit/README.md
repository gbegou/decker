# decker

Four desktop programs for scientists, and the code behind them.

| | |
|---|---|
| **decker Write** | papers, reports and theses, typed straight onto the page you'll print |
| **decker Stage** | slides, with formulas, citations and builds |
| **decker Talk** | your talk on the projector, with your notes and a timer on your own screen |
| **decker Library** | one bibliography, one set of notations and one folder of pictures for all your papers and talks |

![A paper in decker Write](../docs/manual/src/images/write-window.png)

![A talk in decker Stage](../docs/manual/src/images/stage-window.png)

![The presenter view in decker Talk](../docs/manual/src/images/talk-presenter.png)

[Typst](https://typst.app) does the typesetting, and it's built in. You can import papers from LaTeX, Word,
Markdown and Typst, and export them to PDF, Word and LaTeX, with the journal's own class. Your papers and talks
can share one bibliography and one set of notations. Python scripts and AI assistants can work on your documents
too.

## Use it

Start with the [manual](../docs/manual/src/index.md): it covers [installing](../docs/manual/src/install.md) and
your [first document](../docs/manual/src/first-document.md). If you'd rather read it as a website, get
[mdBook](https://rust-lang.github.io/mdBook/) and run `mdbook serve docs/manual --open` from the top folder.

## Build it

You need Rust, Node 22 or newer, and a few libraries, which [building](../docs/dev/building.md) lists for each
system. Then:

```text
cd kit/apps
npm ci
npm run installer        # makes kit/target/installer/…
```

Before you commit, run `node kit/check.mjs`. It should end with "All green".

## Work on it

Start with the [developer guide](../docs/dev/README.md). This folder has:

| Folder | What |
|---|---|
| `crates/` | everything in Rust: the documents, the typesetting, the conversions, the program itself ([map](../docs/dev/architecture.md#the-crates)) |
| `apps/` | the windows for the four apps, and the code they share ([README](apps/README.md)) |
| `python/` | the Python package, for macros and scripts ([README](python/README.md)) |
| `tests/` | documents used by the tests |
| `installer/` | builds the installers |
| `check.mjs`, `check-docs.mjs` | the checks |
