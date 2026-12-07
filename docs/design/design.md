# decker: design of the rebuild

Status: **proposal, awaiting approval.** Nothing is built from this document until it is
agreed. It follows the audit (`audit-2026-12.md`) and the decisions taken with it:

- decker is a **Kit**: *Decker is an Efficient, Cross-platform Kit for Editing and
  Rendering*. Three desktop apps and a command line share one set of libraries:
  **decker Write** (documents), **decker Stage** (slides), **decker Talk** (presenting).
- The code is rebuilt in a new workspace, on the branch `rebuild`, beside the old code,
  which stays as the reference until the switch. Files written by the old version need not
  open in the new one.
- The code must be maintainable by its owner, who is new to Rust (see section 2).

## 1. Principles

1. **The libraries hold the truth; the windows are views.** An app sends operations and
   receives what changed. No editing logic lives in an app.
2. **One model, read by everything.** What a document contains (a footnote, a citation, a
   page break) is a typed element of the model, never syntax hidden in a string that each
   reader scans again.
3. **Every change is an operation with an inverse.** Undo, redo, tracked changes, recovery
   and tests all work on operations.
4. **Each thing is worked out once.** A layout is resolved once and printed by each output.
   A journal is described in one record. LaTeX is tokenized by one tokenizer.
5. **Nothing waits on the window's thread.** Typesetting, checking, importing and exporting
   run on a worker; a newer request replaces an older one.
6. **Problems are data.** Errors and warnings are typed, with a severity, a place and a
   hint, so an app can show them where they belong and a test can assert on them.
7. **The user is not bound to decker.** Documents stay readable text files; LaTeX, Word,
   Typst and pandoc go in and out.

## 2. Code a newcomer to Rust can maintain

These are rules of the rebuild, checked in review and where possible by the compiler.

- **Every crate, module, type, function and field has a doc comment** saying what it is for
  and, where it is not obvious, why it is this way. `#![deny(missing_docs)]` in every crate.
- **Comments explain why, and name the Rust idea when one is used** for the first time in a
  module ("`Option<T>`: a value that may be absent", "a trait: an interface several types
  implement"). A glossary in the developer guide collects them.
- **Plain Rust.** No macros of our own, no clever generics, no lifetimes in public
  interfaces unless a comment justifies them. `unsafe` is forbidden (`#![forbid(unsafe_code)]`).
- **Small pieces.** A function does one thing and fits on a screen (a guide of 60 lines; a
  longer one needs a comment saying why). A file has one subject (a guide of 600 lines
  without its tests).
- **Examples that run.** Public functions that are entry points carry a short example in
  their doc comment, which `cargo test` runs.
- **A developer guide** (`docs/dev/`), written with the code, not after:
  - a tour of the architecture with a diagram, and what happens on one keystroke;
  - one page per crate: its job, its main types, what it must never do;
  - recipes: *add a kind of block*, *add a layout option*, *teach the importer a LaTeX
    command*, *add a journal*, *add an operation*, *add a window command*;
  - how to build, test and debug; how to read a failing test;
  - the glossary of Rust and of decker's own words.
- **A recipe must stay short.** If adding a layout option means touching more than the
  places the recipe lists, the design is wrong and is fixed, not the recipe.
- **Tests are documentation.** One case per file where the cases are data (formulas, LaTeX
  snippets, documents), named for what they show.
- The same holds for the front end: typed, small components, commented, with unit tests.

## 3. Workspace

New code lives under `kit/` until the switch, then moves to the root and the old code is
deleted.

```
kit/
  crates/
    decker-text      rich text: inline elements, character styles, revisions
    decker-science   notations, acronyms, bibliography, citation styles
    decker-doc       the document: blocks, operations, selections, comments, its file format
    decker-slides    the presentation: slides, elements, themes, operations, its file format
    decker-layout    layouts: options, resolution, journals
    decker-typeset   the Typst engine: documents and slides to pages, caret geometry, PDF
    decker-tex       LaTeX: tokenizer, macros, tree; LaTeX math
    decker-convert   importers and exporters (LaTeX, Word, pandoc, Typst, PowerPoint)
    decker-session   an open file: worker thread, undo, typesetting, checks, recovery
    decker-cli       the command line (`decker`)
  apps/
    ui/              shared front end: shell, canvas, inspectors, commands, completion
    write/  stage/  talk/
  tests/
    corpus/          cases as files: formulas, LaTeX, Word, documents, arXiv papers
    e2e/
```

Dependencies go one way, top to bottom of this list: `text` and `science` know nothing of
documents; `doc` and `slides` know nothing of Typst; `session` knows nothing of windows.
Each crate has a small public face; the rest is private.

## 4. Text

A paragraph is a list of **inline elements**, not a string with marks in it:

- `Text` with its character style (bold, italic, a named style, colour…);
- `Math` (a formula in Typst math);
- `Note` (a footnote or endnote, itself inline elements);
- `Link`, `Citation` (keys, locator, form), `Reference` (to a label, with its wording),
  `IndexMark`, `Acronym`, `LineBreak`.

A **revision** (inserted or deleted, by whom, when) can be attached to any inline element,
and to a block or an attribute change as well, so structure is tracked like text.

## 5. The document

- A document is its **metadata** (title, authors, abstract…), its **layout**, its
  **blocks**, its **comments**.
- A **block** is `Block { id, attrs, kind }`. `attrs` holds what any block may have (label,
  placement such as landscape or across columns, a revision). `kind` is one of named
  structures, each with defaults: `Paragraph`, `Heading`, `ListItem`, `Equation`, `Figure`
  (pictures with their crops, caption, alternative text), `Table`, `Code`, `Theorem`,
  `Quote`, `Styled`, and the first-class `PageBreak`, `Contents`, `ListOf`, `Index`,
  `Nomenclature`, `Bibliography`, `Raw` (Typst with its LaTeX twin).
  Adding a field to a kind touches its structure, its file reader/writer and the outputs
  that print it; nothing else.
- Tables and figures use **the same structures** in documents and on slides.
- **Identity.** Every block has an id for the session. An id is saved in the file only
  where something points at it (a comment, a tracked change), so files stay clean.
- **Positions.** A place in the text is `(block, part, offset)`: the part names which text
  of the block (its body, its caption, a cell, a panel's caption), the offset counts
  characters in that text. No flattened pseudo-text.
- **Operations.** `Operation` is an enumeration of everything that can be done (insert
  text, delete a range, set a style, split a block, move blocks, set an attribute, edit a
  cell, change the layout, edit metadata…). `apply(operation)` returns the inverse
  operation. A user action is a **transaction** (a few operations with a name: "Typing",
  "Merge cells"). Undo applies the inverses. Tracked changes are a mode of `apply`.
- **Comments** point at a range by block id and offsets, moved by operations as text
  changes.

### File format

A document is a folder: `document.md`, its pictures, its bibliography (`.bib`), its
notations (`notations.toml`).

`document.md` stays Markdown in pandoc's dialect with a TOML header, because it is readable,
diffs well and other tools read it. Notes, links, citations and references are written in
their Markdown forms and **parsed once on reading** into inline elements. The reader and
the writer of each block kind sit side by side in one file, with a round-trip test.

## 6. The presentation

The slide model of today is sound and is carried over with the same cleaning: elements as
named structures, the same text, tables and figures as documents, operations with inverses
(today's 3,200 lines of editing logic in the app move here), themes and layouts. A
**drawing** in a document is a one-slide presentation, as today.

## 7. Layout

- `Layout` is grouped: `page`, `text`, `headings`, `numbering`, `lists`, `captions`,
  `running` (heads and feet), `notes`, `output` (PDF standard…). The file stores what
  differs from the named base layout, **and the name and version of that base**, so a
  changed default does not silently change old documents.
- `resolve(layout, document)` gives a **`ResolvedLayout`**: lengths in points, numbering
  patterns parsed, running heads as fields, names of figures and tables in the language.
  Typst, LaTeX and Word outputs print this; none works anything out again.
- **A journal is one record** (a TOML file): its class and options, its page, its title
  block, its bibliography style, its names. Import and export both read it. Adding a
  journal is adding a file.
- A shared **walker** numbers sections, figures, tables and equations and resolves
  references once; the LaTeX, Word and pandoc exporters receive the document already
  numbered.

## 8. Typesetting

- Typst source is built with a small **typed builder** (content, string and code contexts
  escape themselves), which records where each piece of text went. No `format!` of source.
- The source of each block is **cached** by the block's hash; a keystroke regenerates one
  block and lets Typst's incremental compilation do the rest.
- Caret geometry keeps today's method (Typst's own spans), behind a tested interface.
- All use of Typst's internals stays in this crate, each behind a function documented with
  the Typst version it was written for, so an upgrade is a list of places to visit.

## 9. LaTeX

- One **tokenizer** (comments, verbatim, catcodes that matter), a **macro table** with real
  expansion (`\newcommand`, `\def`, `\let`, options), and a **tree** of groups, commands
  with their arguments, environments and math.
- The preamble, the body and the formulas are all read from that tree. Handlers are small
  functions registered by command or environment name; the tables of known commands of
  today move over as data.
- **LaTeX math to Typst math is a tree transformation**, written here, with no third-party
  converter and no sentinel words. A formula that cannot be converted is kept as its source
  with a diagnostic saying which command stopped it.
- pandoc Markdown is read straight into the model.

## 10. Diagnostics and errors

- `Diagnostic { severity, code, message, place, hint }`, where `place` is a block, a range
  of text, or a file and line of an imported source. Importers, exporters and the
  typesetter return lists of them. Libraries never mention menus or apps.
- Each crate has one error enumeration (`thiserror`); no `Result<_, String>`.

## 11. Sessions

`decker-session` opens a file and owns it on its **own thread**. It has no knowledge of
windows, so it is tested without one.

- In: operations, queries (text of a range, word count, completion candidates), requests
  (export, import).
- Out: a **view delta** with a revision number: blocks that changed, pages that changed,
  the caret, diagnostics. Typesetting is coalesced: if three keystrokes arrive while one
  typeset runs, one more run covers them.
- Spell checking is per block, cached. Word counts are incremental.
- Undo and redo (transactions), recovery copies and watching the folder for outside changes
  work the same for documents and presentations.
- Several sessions run at once: several documents, several windows; a drawing edited from
  a document is its own session.
- **Completion** is a query: after `@` (labels, citations, acronyms), in a formula
  (notations with their rendered symbol and arguments, Typst symbols), in a command palette.

## 12. Apps

- Tauri and Svelte stay. Commands are thin and asynchronous: they pass operations to a
  session and return its delta. Types shared with the front end are **generated from the
  Rust types**.
- `apps/ui` holds what the apps share:
  - the **shell**: start screen (new, open, recent, import), file menu, unsaved-changes
    guard, status and diagnostics panel, zoom, panels;
  - the **canvas**: selection, drag, snap, resize, shapes, text boxes; used by Stage for
    slides and by Write for drawings, inside Write;
  - **inspectors generated from a description** of the options (a layout option is one
    entry: its name, its kind, its help);
  - a **command registry**: each command once, with its name, shortcut and help; menus,
    shortcuts, the help page and the command palette read it;
  - bibliography, notations, completion;
  - all user-facing words in one table per language.
- **decker Write** opens on documents; **decker Stage** on presentations; **decker Talk**
  presents (audience and presenter windows) and is also what Stage uses to present.
- State lives in small typed modules, components stay small, pure logic has unit tests.

## 13. Tests

- **Corpus**: one case per file under `kit/tests/corpus/` (a formula and its Typst; a LaTeX
  snippet and its document; a Word file and its document; a document and its LaTeX). The
  cases of today's tests are converted into it first; the old converter is run on the same
  inputs as a reference while the new one is built.
- **arXiv set**: the papers of January and March 2021 as a regression run (typesets, page
  count near the original, count of formulas not converted).
- **Properties**: any text escapes and typesets; any operation followed by its inverse
  gives the document back; any document written and read gives itself.
- **Speed**: budgets in the default test run (a keystroke in a 300-page document).
- **e2e**: waits on the revision number, not on delays; runs in parallel; anchors by test
  ids.
- CI runs all of it, with LaTeX installed so no test skips.

## 14. Order of work

Each stage ends with something that runs, its tests green, its pages of the developer guide
written.

1. **Skeleton and rules**: workspace, lints, CI, the developer guide's frame, the corpus
   converted from today's tests.
2. **Text, science, document model**: structures, operations and inverses, `document.md`.
3. **Layout and typesetting**: resolved layout, builder, pages, caret geometry, PDF.
   *Milestone: the command line typesets a document.*
4. **Session**: worker, deltas, undo, checks, recovery, completion queries.
5. **Shared front end and decker Write**: shell, document editor, inspectors, completion.
   *Milestone: Write edits and exports to PDF.*
6. **Exports and imports**: Typst, LaTeX (new front end), Word, pandoc; journals as
   records. *Milestone: the arXiv set passes at least as well as today.*
7. **Slides**: model and operations, canvas, decker Stage, decker Talk, PowerPoint;
   drawings inside Write.
8. **Switch**: the new workspace moves to the root, the old code is deleted, docs and
   README present the Kit.

## 15. Open choices

To settle before or during stage 1:

- **Document file name**: `document.md` (proposed), or keep `paper.md`.
- **Order of stages 6 and 7**: imports and exports first (proposed, since Write is the
  priority) or slides first.
- **Languages of the interface**: English only at first, with the table ready for others
  (proposed).
