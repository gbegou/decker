# decker: design of the rebuild

Status: **approved on 7 December 2026, and built**, all but the last stage: the new code is still in `kit/`, on the
branch `rebuild` (section 16). Read it for the reasons of the big choices. For the code as it is, read
[the architecture](../dev/architecture.md); where the two differ, the architecture is right, and this page says so
where it matters. What works is in [progress](../dev/progress.md). It
follows the audit (`audit-2026-12.md`) and the decisions taken with it:

- decker is a **Kit**: *Decker is an Efficient, Cross-platform Kit for Editing and
  Rendering*. Its desktop apps and a command line share one set of libraries:
  **decker Write** (documents), **decker Stage** (slides), **decker Talk** (presenting), and since
  December **decker Library** (bibliography and notations).
- The code is rebuilt in a new workspace, on the branch `rebuild`. The old code was beside it as the
  reference until 23 December 2026; it is on the branch `main`. Files written by the old version need not
  open in the new one.
- The code must be maintainable by its owner, who is new to Rust (see section 2).
- A document has **versions**, kept with git, and the revisions of other people come in as
  tracked changes (section 12).
- A document is edited **visually or as source**, at will; a Typst project can be edited as
  source (section 13).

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
7. **The user is not bound to decker.** Documents stay readable text files, in a folder
   that is an ordinary git repository; LaTeX, Word, Typst and pandoc go in and out.
8. **Two documents can always be compared.** The difference between two states of a
   document is a list of operations: it serves the source editor, the comparison of
   versions and the review of someone else's work.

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
  - one page per area (a crate says itself, at the top of its `lib.rs`, what its job is);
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

The code lives under `kit/`; it moves to the root at the switch.

```
kit/
  crates/
    decker-disk      what a person is told when the system refuses a file
    decker-text      rich text: inline elements, character styles, revisions
    decker-science   notations, acronyms, bibliography, citation styles
    decker-layout    layouts: options, resolution, journals
    decker-doc       the document: blocks, operations, commands, comments, comparison, its file format
    decker-slides    the presentation: slides, elements, themes, operations, its file format
    decker-typeset   the Typst engine: documents and slides to pages, caret geometry, PDF
    decker-tex       LaTeX: tokenizer, macros, tree; LaTeX math
    decker-convert   importers and exporters (LaTeX, Word, pandoc, Typst, PowerPoint)
    decker-spell     spelling: dictionaries, word splitting, suggestions
    decker-container a document or presentation packed as one file
    decker-papers    the text of a PDF, DOIs and their records
    decker-history   versions of a folder with git: save, list, compare, share, merge
    decker-session   an open file: worker thread, undo, typesetting, checks, recovery
    decker-host      the messages between the windows and the sessions, the log, the macros
    decker-mcp       the tools of `decker mcp`, for assistants
    decker-cli       the commands
    decker-mode      which app or command is asked for
    decker           the program: the apps, their windows and the commands
    decker-mac       on a Mac, the program as the library its apps share
    decker-terminal  on Windows, the small `decker.exe` of a terminal
    decker-corpus    for tests only: reads the cases kept as files under tests/corpus
  apps/
    ui/              shared front end: shell, canvas, source editor, inspectors, commands, completion
    write/  stage/  talk/  library/      each with its browser tests, in e2e/
  tests/
    corpus/          cases as files: formulas, LaTeX, Word, documents, arXiv papers
    files/           files of each month, which later versions must still open
```

Dependencies go one way, top to bottom of this list: `text` and `science` know nothing of
documents; `doc` and `slides` know nothing of Typst; `session` knows nothing of windows.
Each crate has a small public face; the rest is private.

## 4. Text

A paragraph is a list of **inline elements**, not a string with marks in it:

- `Run`: characters with their style (bold, italic, a named style, color, a link…);
- `Math` (a formula in Typst math);
- `Note` (a footnote or endnote, itself inline elements);
- `Citation` (keys, locator, form), `Reference` (to a label, with its wording),
  `IndexMark`, `Acronym`, `LineBreak`.

A link is a character style (like bold), not an element around text: the caret moves
through it as through any text, and offsets stay flat.

A **revision** (inserted or deleted, by whom, when) can be attached to any inline element,
and to a block as well, so structure is tracked like text. An element also carries the ids
of the comments it is in the passage of.

## 5. The document

- A document is its **metadata** (title, authors, abstract…), its **layout**, its
  **blocks**, its **comments**.
- A **block** is `Block { id, attrs, kind }`. `attrs` holds what any block may have (label,
  placement such as landscape or across columns, a revision). `kind` is one of named
  structures, each with defaults: `Paragraph`, `Heading`, `ListItem`, `Equation`, `Figure`
  (pictures with their crops, caption, alternative text), `Table`, `Code`, `Theorem`,
  `Quote`, `Styled`, and the first-class `PageBreak`, `Listing` (the contents, the lists
  of figures, tables and listings, the index, the symbols, the acronyms, the
  bibliography) and `Raw` (Typst with its LaTeX twin).
  Adding a field to a kind touches its structure, its file reader/writer and the outputs
  that print it; nothing else.
- Tables and figures use **the same structures** in documents and on slides.
- **Identity.** Every block has an id for as long as the document is open. Block ids are
  not saved: nothing in the file points at a block (a cross-reference names a label, a
  comment and a tracked change are carried by the text). A comment has an id that is
  saved, since the text refers to it.
- **Positions.** A place in the text is `(block, part, offset)`: the part names which text
  of the block (its body, its caption, a cell, a panel's caption), the offset counts
  characters in that text. No flattened pseudo-text.
- **Operations.** `Operation` is a short enumeration of primitive changes: replace a
  range of a text, insert, remove or move a block, set a block's content or attributes, set
  the metadata, put or remove a comment. `apply(operation)` returns the inverse operation.
  What a person does (typing, splitting a paragraph, merging cells, making words bold) is a
  **command** that builds a **transaction**: a few operations with a name ("Typing",
  "Merge cells"). The commands are the methods of `Editor`; each applies its transaction
  and gives back the one that undoes it, and where the caret goes. When the document
  tracks changes, the commands that type and delete build the tracked form (in one place
  for text, one for whole blocks); changes of structure and of formatting are not tracked.
- **Comments** are kept in the document (who said what, the replies); the passage a comment
  is about is carried by the text itself, as a tracked change is, so it follows its words
  through edits, undo and merges without offsets to keep in step.
- **Nesting.** The blocks are a flat list. A block that belongs to the one before it (the
  second paragraph of a theorem, an equation in a list item) is marked as continuing it.
- **Difference.** `diff(before, after, who)` gives the new document with what differs from
  the old one shown as tracked changes: blocks are matched first (the same, edited, added,
  removed), then the words inside the edited ones. Someone's revision is thus reviewed
  with the same Accept and Reject as changes tracked while typing. A block that moved is
  shown as removed in one place and added in the other.

### File format

A document is a folder: `document.md`, its pictures, its bibliography (`.bib`), its
notations (`notations.toml`).

`document.md` stays Markdown in pandoc's dialect with a TOML header, because it is readable,
diffs well and other tools read it. Notes, links, citations and references are written in
their Markdown forms and **parsed once on reading** into inline elements. The reader and
the writer of each block kind sit side by side in one file, with a round-trip test. The
header holds the title block and the comments. The few things that come back different
from a file (spaces at the ends of a text, for instance) are listed in the documentation
of `decker_doc::format`, and nowhere else.

The writer is **deterministic and friendly to git**: the same document always gives the
same bytes, and a paragraph is written **one sentence per line**, so two people who change
different sentences of a paragraph do not conflict and a diff reads sentence by sentence.

## 6. The presentation

The slide model of today is sound and is carried over with the same cleaning: elements as
named structures, the same text, tables and figures as documents, operations with inverses
(today's 3,200 lines of editing logic in the app move here), themes and layouts. A
**drawing** in a document is a one-slide presentation, as today.

## 7. Layout

- `Layout` is grouped: `page`, `text`, `headings`, `numbering`, `lists`, `captions`,
  `citations` (their style), `running` (heads and feet), `notes`, `output` (PDF standard…). The file stores what
  differs from the named base layout, **and the name and version of that base**, so a
  changed default does not silently change old documents.
- The layout is part of the document (a document holds its `Layout`, changed by an
  operation like the rest), so `decker-layout` knows nothing of documents: what resolving
  needs of one (its language) is passed in.
- `resolve(layout, language)` gives a **`ResolvedLayout`**: lengths in points, numbering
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
- **How a document looks is a Typst template** (`decker.typ`, shipped with decker): the
  source the builder writes only says what the document holds (`#figure-block(..)`), and
  the template, given the resolved layout, says how it is printed. A person who knows
  Typst can read it; an exported Typst project carries it along.
- A block Typst refuses is **set aside**: it is shown as a box with the error and the
  rest of the document is still typeset.
- The whole source is written again at each change and Typst's incremental compilation
  does the rest. (Caching the source of each block was planned; measured, writing the
  source of a 19-page document takes 2 ms of the 60 a keystroke costs, so it is not
  done.)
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
- Each library has one error enumeration (`thiserror`). The host, the command line and `decker mcp`, whose
  errors go straight to a person, return the sentence itself.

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

## 12. Versions and collaboration

`decker-history` keeps the versions of a document's folder with **git**, embedded as a
Rust library (nothing to install). The folder is an ordinary repository: git on the command
line and any git host work on it too.

- **Save a version** with a note; **history** lists versions with their author and date;
  any version can be opened, compared or restored.
- **Compare** two versions: both are read into documents, `diff` gives the operations, and
  the page shows them as tracked changes. Never a diff of text files.
- **Share**: send to and receive from a remote (GitHub, GitLab, a university's server).
- **Someone else's revision**: their version is received; what they changed appears as
  tracked changes under their name, accepted or rejected one by one or all at once. The
  result is saved as a version that records both.
- **Conflicts**: where both changed the same sentence, the two wordings are shown as
  competing changes to choose from. decker never writes conflict markers in `document.md`, and reads those that git left there as the two versions they are. Pictures
  and other binary files are taken whole from one side or the other, on the user's choice.
- The interface speaks plainly: *Versions, Compare, Share, Receive changes*. Git's own
  words (commit, branch, remote, merge) appear only in an advanced panel.
- Branches serve as **drafts**: a named line of work that can be compared with and folded
  into the main one.
- This is collaboration by turns. Editing the same paragraph at the same moment, with two
  cursors, is out of scope.
- Presentations get the same versions. Two are compared slide by slide: added, removed, changed or moved.

## 13. Source editing

A document can be edited **visually** (the page) or **as source** (its Markdown with Typst
formulas), switching at any time. Both are views of one session.

- The source pane is a code editor (CodeMirror): coloring for Markdown, the TOML header
  and Typst math; completion from the session's queries (labels, citations, acronyms,
  notations, Typst symbols); diagnostics underlined where they are.
- The typeset pages stand beside it, live. A click on the page goes to its source and back
  (the positions of section 5 map to lines and columns through the writer).
- An edit of the source is read block by block; `diff` with the document gives operations,
  which the session applies like any others. Undo, tracked changes, comments and versions
  therefore behave the same in both views. Source that does not parse yet is kept as typed
  and marked, the last good state stays on the page.
- **Typst projects.** decker Write also opens a Typst project (`.typ` files) as source
  only: editor, live pages, completion, diagnostics, PDF, versions. There is no visual
  editing of it; *Import* turns it into a decker document for that. It uses the same
  session, pane and typesetter.

## 14. Apps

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

## 15. Tests

- **Corpus**: one case per file under `kit/tests/corpus/` (a formula and its Typst; a LaTeX
  snippet and its document; a Word file and its document; a document and its LaTeX). The
  cases of today's tests are converted into it first; the old converter is run on the same
  inputs as a reference while the new one is built.
- **arXiv set**: the papers of January and March 2021 as a regression run (typesets, page
  count near the original, count of formulas not converted).
- **Properties**: any text escapes and typesets; any operation followed by its inverse
  gives the document back; any document written and read gives itself; applying
  `diff(a, b)` to `a` gives `b`; two revisions that touch different sentences merge without
  conflict.
- **Speed**: budgets in the default test run (a keystroke in a 300-page document).
- **e2e**: waits on the revision number, not on delays; runs in parallel; anchors by test
  ids.
- CI runs all of it, with LaTeX installed so no test skips.

## 16. Order of work

Each stage ends with something that runs, its tests green, its pages of the developer guide
written.

1. **Skeleton and rules**: workspace, lints, CI, the developer guide's frame, the corpus
   converted from today's tests.
2. **Text, science, document model**: structures, operations and inverses, `document.md`.
3. **Layout and typesetting**: resolved layout, builder, pages, caret geometry, PDF.
   *Milestone: the command line typesets a document.*
4. **Session**: worker, deltas, undo, checks, recovery, completion queries.
5. **Shared front end and decker Write**: shell, visual editor, source editor, inspectors,
   completion. *Milestone: Write edits a document both ways and exports to PDF.*
6. **Versions and collaboration**: history, compare, share, review of a received revision,
   conflicts; Typst projects as source. *Milestone: two people revise one document and
   their work is merged in Write.*
7. **Exports and imports**: Typst, LaTeX (new front end), Word, pandoc; journals as
   records. *Milestone: the arXiv set passes at least as well as today.*
8. **Slides**: model and operations, canvas, decker Stage, decker Talk, PowerPoint;
   drawings inside Write.
9. **Switch**: the new workspace moves to the root, the old code is deleted, docs and
   README present the Kit.

## 17. Settled choices

- **Document file name**: `document.md`.
- **Order of stages 7 and 8**: imports and exports first, then slides.
- **Languages of the interface**: English only at first, with the table of words ready for
  others.
