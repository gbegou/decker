# Architecture

A tour of the Kit: what each part holds, which part may use which, and how an edit travels
from a key press to the page. The reasons for these choices are in the design
(`docs/design/design.md`); this page is the map.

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

## The crates

A crate is a Rust library or program: one folder under `kit/crates/` with a `Cargo.toml`
and a `src/`. They are listed from the bottom up; **a crate may use only crates above it in
this table**, never below. This is enforced by Cargo: a dependency that is not written in a
crate's `Cargo.toml` cannot be used.

| Crate | Holds | Uses |
|---|---|---|
| `decker-text` | Rich text: inline elements, styles, revisions | nothing |
| `decker-science` | Notations, acronyms, bibliography, citation styles | text |
| `decker-layout` | Layouts and their resolution, journals | text |
| `decker-doc` | The document: blocks, operations, commands, comments, comparison, `document.md` | text, science, layout |
| `decker-slides` | The presentation: slides, elements, themes | text, science, layout |
| `decker-typeset` | Typst: pages, caret geometry, PDF | all of the above |
| `decker-tex` | Reading LaTeX: tokens, macros, tree, math | text |
| `decker-convert` | Imports and exports | all of the above |
| `decker-history` | Versions with git | doc |
| `decker-session` | An open file on its thread | all but convert and tex |
| `decker-cli` | The `decker` command | the libraries it needs |
| `decker-corpus` | Reads the test cases kept as files | nothing; used by tests only |

What the direction buys: the document model can be read and tested without knowing Typst;
the typesetter can be replaced without touching the model; the session can be tested
without a window.

## The apps

Under `kit/apps/` (built in stages 5 and 8):

- `ui/`: what the three apps share, in Svelte and TypeScript: the shell (menus, panels,
  status), the page canvas, the source editor, the inspectors, the registry of commands,
  completion.
- `write/`: **decker Write**, for documents.
- `stage/`: **decker Stage**, for slides.
- `talk/`: **decker Talk**, for presenting.

An app is a thin Tauri program: its Rust side passes messages between the window and
sessions; it holds no document logic.

## The path of an edit

What happens when a letter is typed in decker Write:

1. The window turns the key into a request: *insert "a" at this position*.
2. The app passes it to the **session** of that file.
3. The session builds an **operation** and applies it to the document (`decker-doc`); the
   inverse goes on the undo stack. The revision number of the document goes up by one.
4. The session asks `decker-typeset` for the pages (next section). If another key
   arrives meanwhile, the stale run is dropped.
5. The session sends back a **delta**: the pages that changed, the new place of the caret,
   new diagnostics, with the revision number they belong to.
6. The window draws the delta. If it carries an older revision than one already shown, it
   is ignored.

## From a document to its pages

What `decker-typeset` does, in the order of its modules:

1. `write`: the document becomes Typst source. The source is built as a tree
   (`source`), so that escaping is done in one place and each piece remembers which text
   of the document it comes from. The source only says *what* there is:
   `#figure-block(..)`, `#theorem-block(..)`.
2. `template/decker.typ`: *how* it looks. It is plain Typst, served to the compiler as
   `/decker.typ`, and takes the resolved layout as an argument.
3. `engine`: the Typst compiler, in a closed world (the source, the document's folder,
   the bundled fonts).
4. `typeset`: if Typst refuses a block, that block is set aside, shown as a red box, and
   the rest is compiled again.
5. `geometry`: the compiled pages are read back to know where each character of each
   text is: that is how the caret is drawn and how a click finds its place.
6. `output`: pages as SVG for the window, PDF for export.

## The files of a document

A document is a folder:

```text
my-paper/
  document.md      the text: a TOML header, then Markdown, one sentence per line
  references.bib   the bibliography
  notations.toml   the notations and acronyms
  figures/         the pictures
  .git/            its versions (hidden)
```

One sentence per line makes versions readable and lets two people change different
sentences of a paragraph without conflict.

## Where to look

| To understand | Read |
|---|---|
| What a crate is for | The top of its `src/lib.rs` |
| A type or function | Its doc comment, or `cargo doc --open` |
| Why something is designed so | `docs/design/design.md` |
| What is built so far | [progress](progress.md) |
