# Architecture

The map of the Kit: what each part is for, and which page tells more. The reasons for the big choices are in
[the design](../design/design.md).

## The idea in five sentences

1. **The libraries hold the truth.** A document is a value in memory, in Rust; the windows
   only show it and send requests.
2. **Every change is an operation.** An operation is a small piece of data ("insert this
   text there"); applying it gives back the operation that undoes it. Undo, tracked changes,
   comparing two versions and merging someone's revision are all built on that.
3. **Each thing is worked out once.** The layout is resolved once and every output prints
   it; numbering is computed by one walker; LaTeX is read by one reader.
4. **Nothing blocks the window.** Each open file lives on its own thread (a *session*);
   the window sends it messages and receives what changed.
5. **The user is not bound to decker.** The file is Markdown and TOML that a person can
   read, and everything can be exported to Typst, LaTeX, Word and PDF.

## The four layers

```text
 apps/          the windows: decker Write, Stage, Talk, Library   TypeScript, Svelte
   |  ^           (what the person did; what to draw)
   v  |
 decker-host    the messages between a window and the documents
   |  ^
   v  |
 decker-session one open file, on its own thread: selection, undo, checks, saving
   |                     |
   v                     v
 decker-doc,             decker-typeset
 decker-slides           the pages, with Typst; where each letter is
 what is written
```

[From a key to the page](architecture/typing.md) follows one letter down these layers and back. It is the first page
to read: every other feature takes the same road.

## The crates

A crate is a Rust library or program: a folder under `kit/crates/` with a `Cargo.toml` and a `src/`. **A crate uses
only crates above it in this table.** Cargo enforces it: a crate cannot use what its `Cargo.toml` does not name, and
refuses a circle.

| Crate | What it is for | Uses |
|---|---|---|
| `decker-disk` | What a person is told when the system refuses a file | nothing |
| `decker-words` | The sentences in the person's language where no window translates them | nothing |
| `decker-text` | Text with styles, formulas, notes, citations and tracked changes in it | nothing |
| `decker-science` | Notations, acronyms, the bibliography | disk |
| `decker-layout` | How a document looks; the journals | nothing |
| `decker-spell` | Dictionaries, which words are wrong, suggestions | disk |
| `decker-container` | A folder packed as one `.dkw` or `.dks` file; its lock; saving safely; what is whole in a damaged file | disk |
| `decker-papers` | The text of a PDF, DOIs, the record of a DOI | nothing |
| `decker-doc` | A document: its blocks, the edits, comparing two, the file `document.md` | text, science, layout |
| `decker-slides` | A presentation: slides, elements, builds, themes, the file `presentation.toml` | doc, science, text |
| `decker-typeset` | Pages from a document or slides, with Typst | words, text, science, layout, doc, slides |
| `decker-tex` | Reads LaTeX: tokens, macros, a tree | nothing |
| `decker-convert` | LaTeX, Word, PowerPoint, pandoc and Typst, in and out | tex, typeset and all it uses |
| `decker-history` | Versions, sharing, merging, with git | disk |
| `decker-session` | An open file: selection, undo, checks, spelling, saving | all above but tex, convert, history |
| `decker-host` | The messages between a window and the sessions; the log; macros | session, history, convert and what they use |
| `decker-mcp` | The tools of `decker mcp`, for assistants | host and what it uses |
| `decker-cli` | The commands (`decker export`...) | the libraries it needs |
| `decker-mode` | Which app or command is asked for, from how the program was started | nothing |
| `decker` | The program: the four apps, their windows (Tauri) and the commands | cli, session, host, mcp, mode, words |
| `decker-mac` | On a Mac, the program as the library its four apps share | decker |
| `decker-terminal` | On Windows, the small `decker.exe` of a terminal | mode |
| `decker-corpus` | Reads test cases kept as files; for tests only | nothing |

`decker-disk` is used by every crate that reads or writes files, so that a file that is refused is explained the
same way everywhere (rule 8 of `wording.md`); the column names it only where nothing else is used.

What this order buys: the document can be read and tested without knowing Typst; a session can be tested without a
window.

`cargo doc --workspace --no-deps --open`, in `kit/`, opens the reference of all of them. The top of each `src/lib.rs`
says what the crate is for and in which order to read it.

## The front end

`kit/apps/` holds the windows: `ui/` is what the apps share, `write/`, `stage/`, `talk/` and `library/` are the apps. They
decide nothing about a document: they send what the person did and draw the answer. See
[the apps and their windows](architecture/apps.md).

## A page for each area

| Page | What it explains |
|---|---|
| [From a key to the page](architecture/typing.md) | the road of an edit, the messages, the session, the typesetting; long documents, numbers that wait, borrowed fonts |
| [Typst code that does not end](architecture/own-code.md) | code of a document that takes all the time or the memory: which code runs first in another process, the limits, the question |
| [Labels, and what is under the hood](architecture/labels.md) | the labels a person sets, the names decker proposes, the exports shown in the window |
| [Captions and references](architecture/captions-and-references.md) | how a caption and a cross-reference look, kind by kind: the options, the words of each language, the exports |
| [Pictures: their caption and their credit](architecture/pictures.md) | what is kept with a picture wherever it is used, and what a figure or a slide prints of it |
| [Pictures made for the size they are shown at](architecture/small-pictures.md) | why a window gets small pictures, who says the size, who makes them, why a PDF has the originals; a picture replaced on the disk |
| [Where things live](architecture/state.md) | who holds the document, the selection, the settings; saving in short; how each app starts |
| [The apps and their windows](architecture/apps.md) | the folders of the front end, several windows on one document, the managers of entries and notations |
| [Slides](architecture/stage.md) | the canvas, the pages of slides, builds, editions, layouts |
| [Editions](architecture/editions.md) | tags, editions and who reads what, for documents and slides; the usual edition, `Printed`, the guard, the numbers |
| [Where content leaves decker](architecture/ways-out.md) | every export and every other way out, and what each does with the parts an edition leaves out; read by a test |
| [Python](architecture/python.md) | which Python runs a macro, decker's own, a design for packages from outside |
| [Themes and pictures of layouts](architecture/themes.md) | a proposal, not built: layouts chosen by their pictures, what a theme should be, why Write has none |
| [decker Talk](architecture/talk.md) | the speaker's window and the audience's, the pen, PDF |
| [The managers and decker Library](architecture/managers.md) | a library by itself, one window for a file, DOI lookup and privacy, summaries, proposals of an assistant |
| [Chapters in files](architecture/chapters.md) | a main document and one file per chapter, a chapter alone, versions, sharing: what is built and what is to come |
| [Files](architecture/files.md) | one file or a folder, what is in it, drawings, Typst projects |
| [Other formats](architecture/formats.md) | how the importers and exporters are made; the Typst source written to be read |
| [PDF](architecture/pdf.md) | the options of an export, the metadata of the file, the anonymous file, the words of a formula for a screen reader |
| [Versions and working with others](architecture/sharing.md) | git behind versions and sharing |
| [Languages and spelling](architecture/spelling.md) | which language a word is in, the dictionaries |
| [Python and assistants](architecture/programs.md) | `decker host`, `decker mcp`, what a program may do |
| [Extensions](architecture/extensions.md) | `extension.toml`, the three places, trust, copies of macros, how to write one; the Exams extension; what installing one would take |
| [Proposing changes of the design](architecture/design-proposals.md) | a layout or a theme changed by an assistant, that the person accepts or rejects |
| [The log and the diagnostics](architecture/log.md) | how decker says what it does |

## Where to look

| To understand | Read |
|---|---|
| What a crate is for | The top of its `src/lib.rs` |
| A type or a function | Its doc comment, or `cargo doc --open` |
| The Rust it is written in | [Rust for Python people](rust.md) |
| Why something is designed so | [The design](../design/design.md) |
| How to add something | [Recipes](recipes.md) |
| What works and what does not yet | [Progress](progress.md) |
