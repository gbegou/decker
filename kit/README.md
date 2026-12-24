# decker

Four desktop programs for scientists, and what they are made of.

| | |
|---|---|
| **decker Write** | papers, reports and theses, typed on the page as it will be printed |
| **decker Stage** | slides, with formulas, citations and builds |
| **decker Talk** | presenting: the slides on the projector, the notes and the time in front of you |
| **decker Library** | the bibliography and the notations that your papers and talks share |

![A paper in decker Write](../docs/manual/src/images/write-window.png)

![A talk in decker Stage](../docs/manual/src/images/stage-window.png)

![The speaker's view of decker Talk](../docs/manual/src/images/talk-presenter.png)

Pages are typeset by [Typst](https://typst.app), inside the programs. Papers go to LaTeX (with the classes of
the journals), Word and PDF, and come from LaTeX, Word, Markdown and Typst. Bibliography and notations are shared
by the papers and the talks. Python scripts and AI assistants can work on the documents too.

## Use it

The [manual](../docs/manual/src/index.md) starts with [installing](../docs/manual/src/install.md) and a
[first document](../docs/manual/src/first-document.md). To read it as a website, with
[mdBook](https://rust-lang.github.io/mdBook/): `mdbook serve docs/manual --open`, at the root of the repository.

## Build it

With Rust, Node 22 or newer, and the libraries that [building](../docs/dev/building.md) lists for your system:

```text
cd kit/apps
npm ci
npm run installer        # makes kit/target/installer/…
```

Before each commit, `node kit/check.mjs` must end with "All green".

## Work on it

Start with the [developer documentation](../docs/dev/README.md). What is in this folder:

| Folder | What |
|---|---|
| `crates/` | everything in Rust: the documents, the typesetting, the conversions, the program itself ([map](../docs/dev/architecture.md#the-crates)) |
| `apps/` | the windows of the four apps and what they share ([README](apps/README.md)) |
| `python/` | the Python package, for macros and scripts ([README](python/README.md)) |
| `tests/` | documents the tests read |
| `installer/` | what makes the installers |
| `check.mjs`, `check-docs.mjs` | the checks |
