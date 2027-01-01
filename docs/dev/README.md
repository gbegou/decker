# Developer guide

For whoever maintains decker, and written for someone who knows programming but is new to
Rust. It covers the **Kit**: the code under `kit/`. (The first version of decker, once under
`crates/`, `apps/` and `python/` at the root, was removed from this branch on 23 December
2026; it is on the branch `main` and in the history.)

## Start here

Ten steps, from no Rust at all to a first change. Each one uses those before it.

| | Do | You then know |
|---|---|---|
| 1 | **Use it.** The manual: [your first document](../manual/src/first-document.md), [your first talk](../manual/src/first-talk.md) | what the program does |
| 2 | **Build it.** [Building and testing](building.md), as far as "Running decker Write while working on it". On Windows, [step by step](building.md#windows-step-by-step) | how to make it run |
| 3 | **See the whole.** [Architecture](architecture.md): the four layers, the table of crates | what each folder is for |
| 4 | **Learn to read it.** [Rust for Python people](rust.md) | the idioms of this code, and where each one is |
| 5 | **Read one crate whole.** [`decker-corpus`](../../kit/crates/decker-corpus/src/lib.rs), the smallest that has a bit of everything | how every crate is laid out and commented |
| 6 | **Follow one letter.** [From a key to the page](architecture/typing.md), with the files open beside it | the road that every feature takes |
| 7 | **Find what is kept.** [Where things live](architecture/state.md) | who holds the document, how it is saved, how an app starts |
| 8 | **Change something.** The recipe [a new command, from the menu to the file](recipes.md#a-new-command-from-the-menu-to-the-file) goes through every layer. Do it, look at the result, throw it away | that you can |
| 9 | **Be sure of it.** [Which test for which change](building.md#which-test-for-which-change) | what to run, and when |
| 10 | **When it goes wrong.** [Finding a problem from afar](diagnosing.md) | how to read what decker says of itself |

A word you do not know is probably in the [glossary](glossary.md).

## I want to…

| | Read |
|---|---|
| read Rust, coming from Python; understand what the compiler says | [Rust for Python people](rust.md) |
| build, run the checks, read a failing test | [Building and testing](building.md) |
| know which test to run | [Which test for which change](building.md#which-test-for-which-change) |
| know who holds something, or where it is on the disk | [Where things live](architecture/state.md) |
| measure how fast a key is shown, or find what is slow | [Speed](speed.md): the benchmarks, the budgets |
| find the cause of a problem | [Finding a problem from afar](diagnosing.md): the logs, the debug mode, how to read them |
| know what happens with the Typst code of a document | [Typst code that does not end](architecture/own-code.md) |
| know where something is and why | [Architecture](architecture.md) and [its pages](architecture.md#a-page-for-each-area) |
| change what an export holds | [Other formats](architecture/formats.md), [PDF](architecture/pdf.md), [labels](architecture/labels.md) |
| work on a thesis: many pages, chapters in files | [Long documents](architecture/typing.md#a-long-document-in-two-steps), [Chapters in files](architecture/chapters.md) |
| add something of a kind that exists | [Recipes](recipes.md) |
| move to a new version of Typst | [What to check again](recipes.md#move-to-a-new-version-of-typst) |
| add a panel, a button, an icon; change a color | [The look of the apps](design-system.md) |
| add a journal | [Add a journal](journals.md) |
| name a command, a label, write a message | [The words of the interface](wording.md) |
| translate the interface, or add a language | [Translating the interface](translating.md), [the French words](glossary-fr.md) |
| write or review code | [Rules of the code](style.md) |
| let a tester who has only a shell use the windows | [Trials](trials.md) |
| know what works, what does not, what comes next | [Progress](progress.md), [Roadmap](roadmap.md) |
| make or test the installers | [The installer](installer.md) |
| make a release | [How a release is made](installer.md#how-a-release-is-made) |
| change the manual or its pictures | [The pictures of the manual](../../kit/apps/manual/README.md) |

## For reference

| Page | What |
|---|---|
| [The design](../design/design.md) | the big choices and their reasons |
| [Python](python.md), [languages](language.md) | the notes behind these two parts |
| [Parity](parity.md) | what the old decker did, and whether this one does |
| [Third-party material](third-party.md) | licenses of what is bundled |
| [Problems of Typst](typst-problems.md) | what decker works around, with the smallest source that shows each |
| [How it was built](history.md) | the notes of each stage |
| Audits: [docs](audits/2026-12-docs.md), [docs again](audits/2026-12-docs-2.md), [ergonomics](audits/2026-12-ergonomics.md), [ergonomics again](audits/2027-01-ergonomics.md), [long documents](audits/2026-12-long-documents.md), [looks](audits/2026-12-looks.md), [looks again](audits/2026-12-looks-2.md), [looks a third time](audits/2026-12-looks-3.md), [speed](audits/2026-12-speed.md), [tests](audits/2026-12-tests.md), [files from anybody](audits/2026-12-files-from-anybody.md), [tests again](audits/2026-12-tests-2.md), [tests a third time](audits/2026-12-tests-3.md), [second use](audits/2026-12-use-2.md), [third use](audits/2026-12-use-3.md), [wording](audits/2026-12-wording.md) and [labels](audits/2026-12-wording-labels.md) | what each audit looked at and found |

Each crate documents itself: `cargo doc --workspace --no-deps --open`, in `kit/`, opens the reference in a browser.
