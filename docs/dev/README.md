# Developer guide

For whoever maintains decker, and written for someone who knows programming but is new to
Rust. It covers the **Kit**: the code under `kit/`. (The first version of decker, once under
`crates/`, `apps/` and `python/` at the root, was removed from this branch on 23 December
2026; it is on the branch `main` and in the history.)

## Start here

An afternoon, in this order:

1. **Use it.** Read the [manual](../manual/src/index.md) as far as the first document and the first talk.
2. **Build it.** [Building and testing](building.md), as far as "Running decker Write while working on it".
3. **See the whole.** [Architecture](architecture.md): the four layers and the table of crates.
4. **Follow one letter.** [From a key to the page](architecture/typing.md), with the files open beside it.
5. **Change something.** The recipe [a new command, from the menu to the file](recipes.md#a-new-command-from-the-menu-to-the-file)
   goes through every layer. Do it, look at the result, throw it away.

A word you do not know is probably in the [glossary](glossary.md). A small crate to read first, as an example of the
style: `kit/crates/decker-corpus`.

## I want to…

| | Read |
|---|---|
| build, run the checks, read a failing test | [Building and testing](building.md) |
| measure how fast a key is shown, or find what is slow | [Speed](speed.md): the benchmarks, the budgets |
| find the cause of a problem | [Finding a problem from afar](diagnosing.md): the logs, the debug mode, how to read them |
| know where something is and why | [Architecture](architecture.md) and its pages |
| add something of a kind that exists | [Recipes](recipes.md) |
| move to a new version of Typst | [What to check again](recipes.md#move-to-a-new-version-of-typst) |
| add a panel, a button, an icon; change a color | [The look of the apps](design-system.md) |
| add a journal | [Add a journal](journals.md) |
| name a command, a label, write a message | [The words of the interface](wording.md) |
| write or review code | [Rules of the code](style.md) |
| know what works, what does not, what comes next | [Progress](progress.md), [Roadmap](roadmap.md) |
| make or test the installers | [The installer](installer.md) |
| change the manual or its pictures | [The pictures of the manual](../../kit/apps/manual/README.md) |

## For reference

| Page | What |
|---|---|
| [The design](../design/design.md) | the big choices and their reasons |
| [Python](python.md), [languages](language.md) | the notes behind these two parts |
| [Parity](parity.md) | what the old decker did, and whether this one does |
| [Third-party material](third-party.md) | licences of what is bundled |
| [How it was built](history.md) | the notes of each stage |
| Audits: [docs](audits/2026-12-docs.md), [docs again](audits/2026-12-docs-2.md), [ergonomics](audits/2026-12-ergonomics.md), [long documents](audits/2026-12-long-documents.md), [looks](audits/2026-12-looks.md), [speed](audits/2026-12-speed.md), [tests](audits/2026-12-tests.md), [wording](audits/2026-12-wording.md) and [labels](audits/2026-12-wording-labels.md) | what each audit looked at and found |

Each crate documents itself: `cargo doc --workspace --no-deps --open`, in `kit/`, opens the reference in a browser.
