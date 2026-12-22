# Developer guide

For whoever maintains decker, and written for someone who knows programming but is new to
Rust. It covers the **Kit**: the rebuilt code under `kit/`. (The old code under `crates/`
and `apps/` stays as a reference until the switch and is not described here.)

| Page | Read it when |
|---|---|
| [Building and testing](building.md) | You want to build, run the checks, or read a failing test |
| [Finding a problem from afar](diagnosing.md) | Something went wrong: what to send, how to read a log, the debug mode |
| [Architecture](architecture.md) | You want to know what lives where and why |
| [Rules of the code](style.md) | You are about to write or review code |
| [Recipes](recipes.md) | You want to add something of a kind that already exists |
| [Working with an assistant](agents.md) | You want an AI assistant to work on your documents (this page is for users) |
| [Add a journal](journals.md) | A journal's LaTeX class should be read and written its own way |
| [Glossary](glossary.md) | A word of Rust or of decker is unclear |
| [Progress](progress.md) | You want to know what is built and what comes next |
| [Roadmap](roadmap.md) | You want the list of what is still to do, in order |

The design, with the reasons behind it, is [`docs/design/design.md`](../design/design.md).
Each crate also documents itself: `cargo doc --workspace --no-deps --open`, run in `kit/`,
opens its reference in a browser.
