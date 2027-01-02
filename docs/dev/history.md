# How it was built

The notes written while the Kit was built, stage by stage (the stages are section 16 of
[the design](../design/design.md)), oldest first. **A note says what was true on its day**: names have changed since,
and most of what a stage "left" was done by a later one. For what works today and what does not, read
[progress](progress.md).

## Stage 1: skeleton and rules (done)

Done:

- `kit/Cargo.toml`: the workspace, with the lints of section 2 (docs on every item, no
  `unsafe`, functions of 60 lines at most, no `unwrap` outside tests).
- The eleven crates as documented skeletons, with their one-way dependencies.
- `decker-corpus`: reads the cases kept as files (`tests/corpus/**.case`) and runs a check
  over a folder of them.
- The corpus (`kit/tests/corpus/README.md`): 147 Typst-to-LaTeX formulas and 31 LaTeX
  snippets from the old tests; 464 LaTeX-to-Typst formulas from the old tests and from
  arXiv papers, with the old importer's output as the reference. A test checks that every
  case is well formed.
- `kit/check.sh` (format, lints, tests, documentation) and the `kit` job in CI.
- The developer guide's frame: building and testing, architecture, rules, recipes,
  glossary.

- `kit/tests/arxiv/`: the list of the 55 papers, how to fetch them, and the old converter's
  results as the baseline.

Left for the stage that builds the code they test: the old tests of the document file
format (stage 2), of the LaTeX and Word exports and of Word math (stage 7). Their inputs
are built in Rust, not data, so they are rewritten rather than converted.

## Stage 2: text, science, document model (done)

- `decker-text`: the text model (`Text`, inline elements, character styles), tracked
  changes, and inline Markdown read and written, one sentence per line. A link is a
  character style, not an element.

- `decker-doc`, so far: the model (blocks as named structures, shared attributes,
  figures, tables, metadata, comments) and the operations with their inverses and
  transactions. A property test undoes random sequences of operations.

- `decker-doc::format`: the file `document.md`, written and read. One file per kind of
  block under `src/format/`, writing and reading side by side; a TOML header for the
  title block and the comments. The few cases that come back different are listed in the
  module's documentation. A property test writes and reads random documents (300 000
  were run when it was written).

- `decker-doc::edit`: the editing commands, as methods of `Editor` that apply a
  transaction and give back its undo and the caret: typing and deleting (tracked when the
  document tracks changes), character styles, splitting and joining blocks, changing
  their kind, lists, adding, removing and moving blocks, tables (rows, columns, merged
  cells), accepting and rejecting changes, comments. A property test runs random
  commands, undoes and redoes each, and saves the document after every one.

- `decker-doc::diff`: two documents compared, the difference shown as tracked changes
  (blocks lined up, then the words of the blocks that were edited). Accepting the
  changes gives the new document, rejecting them the old text; a property test checks
  both.

- `decker-science`: the notations and acronyms (`notations.toml`: read, written, edited,
  checked, written as a Typst module and as LaTeX), the bibliography (`.bib` files read,
  edited and written back), the citation styles, and the completion queries. Carried over
  from the old `deck-core` and cleaned.

## Stage 3: layout and typesetting (done)

*Milestone reached: `decker typeset my-paper/` writes the PDF of a document.*

Done:

- `decker-layout`: the layout as grouped options (page, text, headings, numbering,
  captions, tables, citations, running heads, notes, output). A document stores the name
  of the base it starts from and what it changes. The bases are files under `layouts/`;
  the words a layout prints ("Figure", "Contents") are files under `words/`, in six
  languages. `resolve` turns a layout and a language into a `ResolvedLayout`, where every
  value is worked out: every output prints that and nothing else.
- `decker-doc`: a document has a `layout`, changed by the operation `SetLayout`, saved as
  a `[layout]` table in the header; the metadata names the bibliography files.
- `decker-typeset::source`: Typst source built as a tree and written with the right
  escaping in one place. The tree remembers which text of the document each piece comes
  from.
- `decker-typeset::engine`: the Typst compiler in a closed world: the source, the files
  of the document's folder, the fonts bundled with decker, nothing from the network.
  Errors come back with their place in the source.
- `template/decker.typ`: how everything looks, written in Typst. The Rust side writes
  only *what* is in the document (`#figure-block(..)`, `#theorem-block(..)`); the
  template says how it is printed. A person who knows Typst can read it and change it.
- `decker-typeset::write`: the document written as Typst: every kind of block and of
  inline element, tracked changes (marked, final or original), citations, the list of
  works cited, the notations and the lists of symbols and acronyms.
- `decker-typeset::typeset`: a block Typst refuses is set aside and shown as a red box
  with the error; the rest of the document is still typeset.
- `decker-typeset::geometry`: where every character is on the pages: the caret of a
  position, the position under a click, the line above and below. A test clicks on every
  place of a sample document and finds it again.
- Output: pages as SVG, the document as PDF (plain, PDF/A, PDF/UA).
- `decker typeset <document.md or folder> [-o out.pdf] [--typst]` in `decker-cli`.

- Front matter numbered i, ii, iii up to the first numbered section; a page knows the
  number printed on it (`Compiled::page_label`).
- `decker-typeset::mend`: a `.bib` file Typst refuses for one entry is handed to it
  mended (a date reduced to its year, an unreadable field or entry left out), with the
  list of what was changed. The file on disk is not touched.

Left for stage 4, where it can be measured: the source of blocks that did not change
kept from one run to the next.

Known limits, for later stages:

- A citation's prefix ("see") is not printed.
- Named character and paragraph styles are printed plain: the styles of a document come
  with the inspectors of stage 5.
- Pictures that are Typst files are not handled (drawings came with stage 8).
- No Typst package is bundled (`cetz` and others): to decide with stage 6, Typst projects.
- The numbers of sections and figures are Typst's. The walker that computes them once
  for every output comes with the exports of stage 7.

## Decisions taken while building (the design is updated to match)

- A link is a character style, not an inline element.
- `decker-layout` is below `decker-doc`: a document holds its layout.
- The look of a document is a Typst template (`decker.typ`), not Rust code that writes
  set and show rules.
- The bibliography files are named in the document's metadata; the citation style is an
  option of the layout.
- To decide in stage 8: tables and figures are in `decker-doc`; slides need the same
  structures, so they may move down to `decker-text`.

## Stage 4: the session (done)

Done:

- `decker-doc`: `Diagnostic` (what decker has to say about a document, as data);
  `edit::Command` (the editing commands as data, for a window to send) and
  `Editor::run`; commands to change what a block holds and its attributes (what an
  inspector does).
- `decker-session::folder`: a document's files. A save writes beside the file and
  renames, so a crash never leaves half a file; a recovery copy holds unsaved work and
  is offered at the next opening.
- `companions`: the notations and the bibliography files, read with the document and
  again when they change; one that cannot be read is a diagnostic, never a failure to
  open.
- `history`: undo and redo, with the caret put back; letters typed in a row are one
  step.
- `view`: after a change, only the pages that differ are drawn and sent.
- `check`: unknown citations and references, labels used twice, missing pictures; with
  what the typesetter and the bibliography mending report, one list, errors first.
- `count`, `complete`: words and characters; what to offer after `@` (labels, acronyms,
  works) and in a formula (notations).
- `open`: `OpenDocument`, the session without its thread. Files changed by another
  program are read again, unless unsaved work would be lost (then the app asks).
- `worker`: `Session`, the thread. Requests in, events out; questions with
  `session.ask(|open| …)`; typesetting when the queue is empty.
- `decker-doc::walk`: where the caret goes next, by place and by word, from one text to
  the next and onto blocks without text.
- `open/input`: the keyboard and the mouse. A window sends what the person did
  (`Input`: a key, typed text, a click, a drag); the session keeps the selection and
  applies the rules of editing (Backspace at the start of a paragraph joins it to the
  one before, Tab goes to the next cell, a click on an equation selects it…), then says
  what to draw (`Shown`: the caret, the boxes behind selected text).
- `decker check <document>` lists the diagnostics; `decker typeset` opens the document
  as the apps do.

- Timing, as it was then (now: [speed](speed.md)): on 19 pages,
  a keystroke is shown in about 60 ms, of which 40 are Typst laying out again, 10 reading
  where everything is, 6 drawing the page that changed and 2 writing the source. Keeping
  the source of unchanged blocks, planned in the design, would save part of those 2 ms:
  it is not done. Typst's memory of past runs is trimmed after each run.

- Every type a window sends or receives serialises to JSON (`serde`) and has its
  TypeScript type written from the Rust one (`ts-rs`), doc comments included.
- `decker-host`: the open sessions of an app, and the calls, replies and pushes a
  window exchanges with them. Tested by playing an editing session in JSON.

Moved to stage 5:

- Spell checking (per block, cached): needs dictionaries; to settle with the front end.
- Presentations in a session: with stage 8.

## Stage 5: the shared front end and decker Write (done)

Done:

- `decker serve`: the sessions behind a web socket, so that the front end runs in a
  plain browser while it is developed and tested.
- `kit/apps/` is one npm workspace: `ui/` (what the apps share) and `write/`.
- `ui/backend`: the one interface through which a window talks to the Rust side, with
  its web socket form; `ui/document`: an open document as a window holds it (pages,
  caret, remarks), which key means what; `ui/commands`: the registry of commands, with
  shortcuts; `ui/words`: every word of the interface, in one table; `ui/parts`: the
  pages (caret, selection, keyboard, mouse), toolbar, outline, remarks, status bar.
- `write/`: decker Write. Opens a document (also the one it is started for), shows its
  pages, edits them with the keyboard and the mouse; character styles, paragraph style
  (paragraph, headings, lists, quotation), undo and redo, save, export as PDF, zoom,
  outline, remarks, command palette, recovery of unsaved work, files changed outside.
  Its Rust side (`src-tauri`) is one command that passes calls to `decker-host`.
- Editing as source, beside the pages (CodeMirror). What is typed is read as a document
  and the open document is changed into it with ordinary operations
  (`Editor::rewrite`): one step of undo, and the blocks that did not change keep their
  identity. The side the keyboard is in wins; the other follows.
- Formulas: a formula in a line (`Input::Put`) and an equation on its own
  (`Input::PutBlock`) are inserted from the menu or the keyboard, and written in the
  panel of what is selected, the page showing them as they are typed. A double click
  selects a formula, a citation or a reference in a line; its panel changes it
  (`Input::SetAtom`): how a citation or a reference is printed, where in the work.
- Completion: typing `@` in the page offers the labels of the document, the acronyms
  and the works of the bibliography; the one chosen is put in the line as a
  cross-reference, an acronym or a citation (`Input::Complete`).
- Tables: a table is inserted from the menu, filled with the keyboard (Tab goes from
  cell to cell), and changed from the Table menu (rows and columns added and removed)
  and from its panel (alignment of the column, rows that are the header).
- Figures: a picture is chosen, copied into `figures/` in the folder of the document
  (never over another picture) and put in a figure; the panel of the figure sets what
  the picture shows, its width and its label.
- Reviewing: tracking is switched on and off (`Command::SetTracking`); the panel
  "Changes and comments" lists the tracked changes and the comments in the order of
  the document (`decker_doc::review`), goes to each, accepts or rejects a change,
  answers, resolves and deletes a comment. A comment is written on the selected text.
- Start screen: a new document (a folder with its `document.md`, never over a
  document that is there), the documents opened lately, the name of the person. The
  name signs tracked changes and comments; it is changed from File, and a session
  signs with the new one at once (`Call::SetAuthor`).
- The panel of the document: the title block (title, authors, abstract, keywords,
  date, language) and the layout (the layout to start from, the paper, and the
  options most used). The fields of the layout are drawn from a description
  (`ui/src/document/fields.ts`): an option is added to the panel with one line.
- Notes, code, theorems: a note is put at the caret, which goes into it
  (`Input::PutNote`); a block of code is written in its panel; a paragraph becomes a
  theorem, a lemma, a proof… from the list of paragraph styles, and is named in its
  panel.
- Copy, cut and paste. What is copied is the selection as source (the Markdown of
  the file), so that it comes back with its formulas and styles; text from another
  program is pasted as plain characters, a paragraph per line, unless "Paste as
  Markdown" is asked. Blocks pasted in the middle of a paragraph go between its
  halves; a paste is one step to undo (`History::join_since`).
- Find and replace: a bar above the pages; the finds are counted and gone through
  one by one, replaced one by one or all at once in one step to undo
  (`Document::find`, `Editor::replace_all`). Capitals and whole words are options.
- A menu bar with every command; shortcuts work wherever the keyboard is, except those
  a field has its own meaning for.
- What a window is shown of the selection now carries the character style and the
  kind of text at the caret, so that the toolbar shows them.
- Tests: unit tests of the front-end logic (`npm test`); `npm run e2e`, which drives
  decker Write in a browser from key presses to the file on disk; `npm run smoke`,
  which starts the real app in its window and edits a document there.

Left in this stage:

- Source editing: colouring of the header and of Typst formulas, completion,
  diagnostics underlined, a click on the page going to its source. Edits of the source
  are not tracked changes yet. Typst projects are stage 6.
- Inspectors: cropping a picture, panels of a figure; affiliations of
  authors, margins and running heads of the layout. Those of blocks are written by
  hand; they can move to descriptions like the layout's.
- Inserting: lists of contents and figures, page breaks. Completion of notations in a formula.
- Reviewing: the changes of one author only, comments shown in the margin of the
  page, changes of a whole block made by the window.
- Settings beyond the name: language of the interface, theme.
- Spell checking.
- Clipboard: pictures, and rich text from other programs (HTML) (done later: see "The clipboard with other programs").

## Stage 6: versions and working with others (done, with the leftovers listed)

Done:

- `decker-history`: the versions of a document's folder, kept with git through the
  `git2` library (no `git` program is needed). `Versions::start`, `save` (never an
  empty version), `list`, `file_at`, `restore`. A folder that is inside someone's own
  git repository is left alone (`HistoryError::Inside`, `kept_elsewhere`).
- The host (`decker-host/src/versions.rs`): `Call::Versions`, `SaveVersion` (saves
  the document first), `RestoreVersion` (keeps the present state as a version, brings
  the old one back, makes it a new version: nothing is ever lost), `CompareVersion`.
- Comparing was not a separate view at first (it is now: see architecture/sharing.md): it gave the open
  document tracked changes that say what changed since the version
  (`decker_doc::diff`, then `Editor::rewrite`). They were reviewed in the panel of
  changes like any other, and one undo took the marks away.
- decker Write: the Versions panel (File or View menu) with "Save version",
  "Compare" and "Go back"; a browser test covers the three.

- Sharing (`decker-history/src/share.rs`, `decker-host/src/sharing.rs`): a document is
  shared with a place (a git host over HTTPS, or a folder everyone reaches, which is
  made a bare repository). "Send" pushes (after saving unsaved work as a version, and
  only if nothing of the others is missing here); "Receive changes" fetches, and
  "Join a shared document" on the start screen clones.
- Receiving never lets git merge the text. `decker_doc::merge` (a three-way merge on
  blocks, `diff/merge.rs`) makes our document with their changes; compared with ours
  it shows their changes as tracked changes under their name. Where both changed the
  same paragraph, their wording is the change and rejecting it keeps ours. Their
  pictures and other files are copied in, unless we changed the same file (ours is
  kept and named). The result is a version with both histories behind it.
- A place that asks who is there: the window asks for a user name and an access
  token, kept in memory while the app runs; the keys git keeps on the computer are
  tried first.
- Typst projects (`decker-session/src/project.rs`, `decker-host/src/project.rs`): a
  path that ends in `.typ` opens as source only. The window shows the source beside
  read-only pages, Typst's errors with their line in the remarks, saves, exports PDF.
- Saving while the keyboard is in the source editor first sends what was typed
  (`OpenDocument.flush` in the front end).
- *Milestone reached:* two people revise one document and their work is merged in
  Write (`decker-host/tests/host.rs`, and a browser test with two windows).

To do:

- Drafts (branches) and the advanced panel with git's own words.
- Choosing which side's picture to keep when both changed it.
- A change received is signed with the name of who saved the latest version, even
  when several people worked since; the title block and the layout are taken from
  them without being shown as changes.
- Sending and receiving run on the thread of the call: in `decker serve` the pages of
  that window wait meanwhile.
- ssh addresses (`git@host:…`) are not supported: HTTPS or a folder.
- An e-mail address in the settings, for signing versions that are shared.
- Typst projects: versions and sharing (the host's calls take a decker document),
  completion and colouring for Typst in the editor, a recovery copy, a watch on
  changes made by other programs, packages (`@preview/…`), a main file below the top
  of its folder, and *Import* into a decker document from the window. The command
  palette still lists the commands of a document.

## Stage 7: exports and imports (done, with the leftovers listed)

Done:

- `decker-convert::typst_project`: a document written as a folder that Typst alone
  can typeset (`main.typ`, decker's template, the notations, and every file Typst
  read while typesetting: `Files::used`). In Write: File, "Export as a Typst
  project…" (`Call::Export` with an `ExportFormat`).
- Fixed on the way: a word typed while the clock passed from one second to the next
  was listed as two tracked changes (`Text::revisions` now joins neighbouring changes
  of one person whatever their dates).

- `decker-convert::math::latex` and `math::omml`: a formula (Typst math) written as
  LaTeX math and as Word's math, carried over from the old converter and split into
  small files. Both find Typst's symbols in Typst's own table (the `codex` crate,
  `math/symbols.rs`).
- `decker-convert::latex`: a document written as LaTeX (`main.tex`, `notations.tex`,
  the bibliography and the pictures copied beside). Numbering, cross-references and
  the list of works are left to LaTeX (`\autoref`, natbib); a class named in the
  layout replaces `article` and the page setup. What LaTeX cannot be told is a
  diagnostic. A test compiles the exported folder with pdflatex and bibtex when they
  are installed. In Write: File, "Export as LaTeX…". At the terminal:
  `decker export report --to latex` (and `--to typst`). What could not be written is
  listed in both places (`Reply::Exported`).
- `decker-tex`: the LaTeX reader's front end (tokenizer, macros with bounded
  expansion, tree with arguments by signature, preamble and body, `\input`), with its
  problems as data.

Left for later in what is done:

- LaTeX export: a named character or paragraph style is not written; SVG pictures are
  reported, not converted.
- `decker-tex`: `\def` with delimited parameters, catcode changes and group scoping
  of definitions are not supported (see the crate's documentation).

- `decker-convert::pandoc`: a document written as pandoc Markdown (YAML header, TeX
  math, tracked changes accepted, notations as macros pandoc expands). A test runs
  pandoc on the result when it is installed. In Write (File, "Export as pandoc
  Markdown…") and at the terminal (`decker export report --to pandoc`).
- `decker-convert::from_latex`, first version: a LaTeX document read on `decker-tex`
  (title block, class, headings, paragraphs and styles, accents, citations,
  references, notes, lists, theorems, figures with panels, tables with
  `\multicolumn`, code). What is not known is a diagnostic with its line.
  Formulas are not converted yet (their LaTeX stands in). At the terminal:
  `decker import paper/main.tex`, which reads the `\input` files too; not in Write yet.

- `decker-convert::docx`: a document written as a Word file. Tracked changes and
  comments are Word's own; formulas are Word's math; numbers and cross-references
  are fields (`numbers.rs`, now in `decker-doc`, works the numbers out); citations are printed in a
  plain author–year or numeric form. A test opens the file with LibreOffice when it
  is installed. In Write (File, "Export as a Word file…") and at the terminal
  (`decker export report --to word`). Not done: CSL citation styles, SVG and PDF
  pictures (a placeholder and a diagnostic), Zotero fields.
- `decker-convert::math::from_latex`: LaTeX math to Typst math, a transformation of
  the `decker-tex` tree; the importer uses it. The 52 arXiv papers of the test set
  are all imported, and 49 of the imported documents typeset.

- `from_latex`: the works of a `.bbl` file or of `thebibliography` become
  `imported.bib` when the `.bib` is not shipped (arXiv papers seldom ship it); a
  label in a paragraph names its section; labels are made safe for decker.
- `decker-convert::from_pandoc`, `from_typst` and `from_docx` (with
  `math::from_omml`, Word's math as Typst): pandoc Markdown, Typst written by hand
  and Word files read as documents. Each module's documentation lists what does not
  come back from decker's own export.
- `decker import` reads all four, told apart by the ending of the file (`.tex`,
  `.md`, `.typ`, `.docx`): `decker_convert::import`. In Write: "Import…" on the
  start screen and in the File menu (`Call::Import`); the new document opens with
  the list of what was not understood.
- A Word file keeps, in a part of its own (`docx/kept.rs`), the bibliography files,
  the exact labels and keys, and the document it was made from. "Merge a Word
  file…" in Write (`Call::MergeWord`, `decker-host/src/word.rs`) brings in what a
  co-author changed in Word as tracked changes: a three-way merge whose base is the
  kept document seen through Word (`from_docx/back.rs`), so that what Word cannot
  hold is not lost.
- `kit/tests/arxiv/run.sh`: the run over the arXiv set, compared with the baseline.
- Journals as records (`decker-layout/journals/`, [Add a journal](journals.md)): 14
  records (REVTeX for the APS, PRL and AIP, `elsarticle`, `aa`, `mnras`, JHEP,
  `acmart`, `IEEEtran`, `svjour3`, `llncs`, `jfm`, `amsart`, and `article`; `aastex` and `epl2` since) and five
  more bases for their pages. The importer takes a journal's page and reads its title
  block with its commands; the LaTeX export writes the title block with them. A test
  typesets a paper with each class installed.

To do, in this order:

- One `Imported` for all importers (the Word one has its own, with the content of
  its files).
- The arXiv set (`kit/tests/arxiv/run.sh`), 9 December: 52 of 52 papers typeset
  (old converter: 52), 12 typesetting errors in all, 43 formula remarks (old: 336
  formulas left as LaTeX), 77 unknown commands (old: 187), and 33 of 45 papers
  within a page of the original's length (old: 32). An imported paper now takes the
  page its class, its preamble and the style files beside it set. Still off: classes
  with no journal record (`epl2`, `aastex63`), the MNRAS papers (1 to 4 pages long,
  cause not checked), papers whose TikZ figures are left out, and two papers whose
  reference page count looks wrong.

## Stage 8: slides (done, with the leftovers listed)

Done:

- `decker-slides`, the model: slides, elements (text boxes, pictures, videos, shapes,
  tables, formulas, Typst, plans, groups), themes, layouts and placeholders, builds
  (`Look::at` a click), the title block shared with documents.
- The file, `presentation.toml` (`decker_slides::format`), with round-trip tests.
- Operations with inverses (`Presentation::apply`), and property tests.
- The editor (`decker_slides::edit`): the selection, the commands as data
  (`Command`), copy and paste (`Clipboard`), each command a transaction with its undo.
  `Editor::rewrite` changes a presentation into another (an edited source).
- Typesetting (`decker_typeset::slides`): one page a slide or a click, elements Typst
  refuses set aside and placed at their slide (`Place::Slide` in `decker-doc`'s
  diagnostics), the frames of the elements for the canvas, `hit`. `decker typeset` and
  `decker check` on a presentation, through its session; `decker check` names the slide
  and the element.
- The session of a presentation (`decker-session/src/slides/`, see the architecture):
  commands, selection, undo with typing grouped, saving, recovery, the watch on the
  files, the source, copy, pages by slide, presenting at a click, PDF of slides or of
  clicks, a new presentation from a title and a theme.
- In the host: presentations beside documents and projects, their calls
  (`CreatePresentation`, `SlidesRun`, `SlidesSelect`, `SlidesUndo`, `SlidesRedo`,
  `SlidesModel`, `SlidesCopy`, `SlidesPresent`, `SlidesExportPdf`) and pushes
  (`SlideDelta`, `SlideShown`), and `SlidesInput` for the keys and clicks of a text, in the wire; `decker serve` serves them. `Export` with
  `ExportFormat::PowerPoint` writes a presentation as a .pptx; `Import` of a .pptx makes
  a presentation.
- The shared front end for slides (`apps/ui/src/slides`, `apps/ui/src/parts/slides`):
  `OpenPresentation`; the canvas (select, Shift to add, drag with snapping to the
  edges and middles of the slide and of the other elements, resize by eight handles
  with the opposite one fixed, Shift to keep the proportions, turn by a knob in steps
  of 15° with Shift, nudge by arrows, Tab to the next element, Delete, copy, cut,
  paste, duplicate); the sorter (select, drag to
  reorder, add, Delete; duplicate and draft by the Slide menu on the slides chosen
  there); the notes; the inspector built from field descriptions (place, the fields
  of each kind of element, paragraphs, builds, the slide's layout, section,
  background, transition); present mode. The pure logic has vitest tests.
- decker Stage (`apps/stage`): start screen with new, open, recent and import of a
  .pptx; the editor window with menus, toolbar, palette, status bar, remarks, the
  source of `presentation.toml`; exports to PDF (slides or clicks) and to PowerPoint;
  present mode (F5 or Mod+Enter, Esc leaves). Its Tauri side mirrors Write's. Browser
  tests in `apps/stage/e2e` (21).
- decker Talk (`apps/talk`, see the architecture): start screen (open, recent); the
  presenter's view (the moment shown, the next one, the notes with their styles, slide n
  of N and the click, clock, timer to start, pause and reset, a strip to go to any
  slide, the keys of a speaker: arrows, Space, Page Up/Down, Home/End, digits and Enter,
  B, Escape; the slides not in the talk skipped); the audience's window (the moment, black around,
  cut and fade transitions, videos in the app). The two windows stay in step through
  the session (`SlidesShowMoment`, `SlidesFollow`, `Event::Presenting`); `decker serve`
  shares one host between tabs for it. Its Tauri side opens the audience on the second
  screen. Pure logic in `ui/src/slides` (`present.ts`, `timer.ts`, `notes.ts`) with
  tests; browser tests in `apps/talk/e2e` (9).
- Typing on the slide itself. `decker_typeset::slides::geometry` reads where the
  letters of each element are from the slide's page, with the document's own reading
  and `Geometry`; a turned element's letters are given in its own directions. The
  session keeps a caret and a selection in one element (`SlideInput`: arrows, words,
  line and text ends, Shift to extend, select all, click, drag, double click for a
  word, triple for a paragraph, typing, deleting, Enter, Tab to the next cell) and
  sends them in `SlideShown::text`. Stage draws the caret (blinking) and the selection
  on the canvas, turned with the box; a hidden field takes the keys and the input
  methods; Escape leaves the text. A formula is one place. The cells of a table are
  clicked and typed on the canvas. Bold, italic, underline, strike and clear style are
  in Stage's Format menu and toolbar, with Write's names and shortcuts.
- Drawings inside Write (see the architecture, "Drawings in a document"). A drawing is
  a folder `*.drawing` in the document that holds a presentation of one slide; the
  figure names it. On the pages it is a vector picture (SVG) in the document's fonts;
  what Typst refuses in it is a warning at the figure. Exports: a Typst project gets the
  SVG, LaTeX and pandoc a PDF, Word a PNG, with a diagnostic when a drawing cannot be
  made. The host has `AddDrawing`, `OpenDrawing` and `Refresh`. Write has Insert >
  Drawing and Insert > Edit the drawing, a double click on the figure, a button in the
  inspector; the canvas of Stage with its insert tools, typing on the slide, the
  `ElementPanel`, the size of the drawing; Done goes back to the text. While a drawing
  is open undo is the drawing's; it is saved on Done and on Mod+S, and the pages follow.
  Tests in Rust (doc, slides, typeset, convert, session, host), vitest
  (`document/drawing.ts`) and one more browser test in `apps/write/e2e` (33).
- The canvas, more: a rubber band selects what it touches (Shift adds); a picture
  dropped on the canvas or pasted from the clipboard is copied into the folder
  (`AddPictureData`, in the app and in a browser) and placed where it was dropped;
  Enter enters a group as a double click does; the caption of a picture is typed on
  the canvas. A style set at a bare caret (bold, then type) is taken by the letters
  typed next. Browser tests in `apps/stage/e2e/canvas.test.mjs`.
- Layouts and themes on the canvas: Slide › "Edit layouts and themes" shows a strip of
  the themes and layouts; the one chosen is drawn on the canvas (its own page,
  `SlideDelta::design`) with the frames of its elements, which are selected, moved,
  resized, inserted and deleted as a slide's; its font, size, colours and background
  are in the inspector. Browser test in `apps/stage/e2e/design.test.mjs`.
- A slide's visibility (see the architecture, "Visibility: the talk and the handout"):
  in the talk and the handout, the talk only, the handout only, or a draft
  (`decker_slides::Visibility`; `visibility = "talk" | "handout" | "draft"` in the file,
  the old `hidden = true` read as a draft). `{{slide}}` and `{{slides}}` count the
  slides of the output being made (the output is an option of the compile); the editor
  shows the talk number, else the handout number. Three PDFs: the talk (one page a
  click), the handout (one page a slide), everything with drafts; `decker typeset --of`.
  Talk and present mode skip what is not in the talk. Stage: the four values in the
  slide's menu and inspector, marks on the thumbnails, "Draft" to toggle. PowerPoint:
  what is not in the talk is a hidden slide; a hidden slide comes back in the handout
  only. Tests in Rust, vitest and both apps' browser tests (`stage/e2e/visibility.test.mjs`).
- decker Talk, more: a slide with a Push transition pushes the one before out; the
  builds of a click fade in for as long as they take; videos inside a group play,
  turned with it; `decker serve` gives the files of an open presentation's folder
  (`/media/<session>/<path>`, nothing outside the folder, not to pages of other
  sites), so videos play in a browser too; a red pointer dot on the audience's window
  while L is held or the Pointer button is on. Browser tests in
  `apps/talk/e2e/audience.test.mjs`.
- The sorter's menu: a right click on a thumbnail, or its "⋯" button, duplicates,
  drafts (shown checked when a draft) or deletes the slide, sets its visibility, or
  adds one after it, with a layout chosen from the presentation's. Browser tests in
  `apps/stage/e2e/sorter.test.mjs`.

Left, in this order:

- decker Talk, smaller: a build that moves or grows is drawn as a fade to where it
  ends (the window shows pictures of whole moments); Stage has no "Present with decker
  Talk" (two programs); no pen on the slide; a formula in the notes is shown as
  written, not typeset.
- Drawings, what is still limited: the pages follow a drawing when it is saved (Done,
  Mod+S), not at each change; the text of a drawing takes the document's fonts but the
  slide's size of letters; a drawing is typeset again only when its `presentation.toml`
  changes, not when only a picture inside it does; undoing the insertion leaves the
  drawing's folder; the drawing takes the place of the pages while it is edited, rather
  than being edited on the page; Word gets a raster picture; a missing drawing is told
  twice (the missing picture and the figure set aside).
- Typing on the slide, what is still limited: the letters are where the last
  typesetting put them, so just after a key the caret is drawn on the old page until
  the new one arrives (a fraction of a second; left so on purpose: a guess of where
  the letter goes before Typst sets it would be wrong at line ends, in formulas, with
  kerning); a selection stays in one text, so it
  cannot cross the cells of a table; an empty caption of a picture has no caret drawn
  until a letter is typed (it is not on the page); the texts of the elements of a
  layout or a theme are not typed on the canvas (their letters are not read from the
  layout's page), only in the source.
- Visibility, what is still limited: the PDF of the handout is typeset at each export
  (not kept); a round trip through PowerPoint turns a draft into a slide of the
  handout only, and a slide of the talk only into one shown everywhere (PowerPoint has
  one switch); the numbers of a thumbnail follow the editor's rule, so a slide of the
  handout only shows its handout number there. The status bar says "Slide 7 (handout 9)
  of 12" when the two numbers differ (since 22 December).
- Smaller: the strip of layouts and themes lists names, not pictures, and has no
  buttons to add, rename or delete one (the commands exist: `AddLayout`,
  `RenameLayout`…); the placeholders of a layout are not drawn on its page, nor
  moved there (their places are in the source); a slide moved to
  or from the first rank is sent again; a picture dropped or pasted travels whole in
  one message (base64), so one of more than about 48 MB is refused by `decker serve`.

## After the parity audit: the gaps of the Write window

- Closed in `kit/apps`: character formats (superscript, subscript, small capitals, highlight, colour, links with Mod+K, character styles by name), the whole Insert menu (page break, lists, index and its entries, raw Typst, heading keys), the inspector panels of figures (panels, crop, alt text), tables (merged cells, widths), headings and list items, the layout panel's remaining keys, the word count of the selection and the section, Save as (`Call::SaveAs`) and the page of keys (F1, read from the registry). `parity.md` says which rows are now **has**.
- Left: paragraph spacing, LaTeX class and affiliations in the layout panel; counting words by part; Ctrl+click on a link; reorganizing sections from the outline and a PDF with the changes accepted (the session offers neither); character styles still print plain until Typst definitions exist.
- Closed afterwards: Typst definitions of one's own (`definitions.typ` beside `document.md` or `presentation.toml`: formulas, styles of paragraphs and characters, the layout's own template), bundled CeTZ and cetz-plot (offline, `@preview/...` from the program only), and the `fonts/` folder with a diagnostic for a missing font. The session watches `definitions.typ` and the font files with the other companions.
- Left of these: the Typst-project export does not copy `fonts/` nor the layout's template (the session's own run does use it); no window panel edits the definitions yet (the file is edited in any editor); a presentation has no layout template.
- The bibliography manager (View > Bibliography, Insert > New work): `BibSource` edits a `.bib` file without rewriting what it did not touch, the session changes works as one step of undo each (`Call::Works`, `Call::ChangeWorks`), and a renamed key takes every citation with it (`Command::RenameCitations`). Browser tests in `write/e2e/bibliography.test.mjs`; the Write browser tests are now 43.
- Keywords of works: the `keywords` field as chips with suggestions (case and accents ignored, document and library merged), a Keywords view (count, rename, merge, delete, near-duplicate hints), a filter by keyword, and a search that matches keywords. The logic is in `decker-science/src/bib/keywords.rs`; only the works concerned are written again, with the file's own separator.
- The master library: a path in `settings.toml` of the config folder (`DECKER_CONFIG_FOLDER` overrides the folder), read when the panel opens or on "Reload", parsed once and listed as summaries (5,000 works: 28 ms to read, 9 ms to list, release build). Cite and Add copy the entry as written (`BibChange::FromLibrary`, one undo step with the citation); a key with other content is a clash, the person picks a side; Update from / Send to the library; Keep only cited works; Add missing cited works. Changes to the library are one atomic file write and outside undo.
- Browser tests: 49 for Write (4 new: keywords rename and merge, the form, cite from the library, a keyword renamed in the library); `session/tests/library.rs` and `library_budget.rs` (release timing).
- Left out of it: fetching a work by DOI or arXiv (needs the network), and Stage (a presentation has no manager); `@string` names an imported entry uses are not brought along.

## The clipboard with other programs (Write)

- Copy puts the source (Markdown, as before) and an HTML fragment on the clipboard: headings, bold, italic, underline, strike, code, sub- and superscripts, links, nested lists, tables (header, alignment, merged cells), quotations, code, theorems, notes as a numbered list after the text. A formula is written as its LaTeX between dollar signs (`$x^{2}$`, `$$…$$`), with the Typst source in `data-typst` so that decker reads it back; a pasted-in picture or figure is a line naming it.
- Paste reads, in this order: decker's own copy (source, as before), a picture alone, the HTML of another program, plain text. HTML goes to the host (`Call::PasteHtml`), is read by `decker-convert/src/html` (html5ever through `dom_query`) and reaches the session as `Input::PasteBlocks`; one undo step. Word's `mso-` markup, comments, `<style>`, `<script>`, colours and fonts are dropped; Word's list paragraphs (`mso-list`) and Google Docs' `font-weight:normal` wrapper are understood; KaTeX/MathML formulas come in as formulas.
- Mod+Shift+V pastes plain text (`pastePlain`); "Paste as Markdown" (`pasteSource`) stays in the Edit menu, with no key.
- A picture (PNG, JPEG…) on the clipboard is stored with `AddPictureData` and put in a figure (`OpenDocument.pastePicture`); Stage's PNG-from-pixels code moved to `ui/src/backend/clipboard.ts` and is shared.
- With the caret in a table cell, tab-separated text, a table copied in decker or an HTML table is written over the cells from the caret's cell; rows and columns are added where it does not fit (`decker-session/src/open/input/paste.rs`).
- New calls: `CopyRich` (answered by `CopiedRich`) and `PasteHtml`; a new input, `PasteBlocks`. Browser tests in `write/e2e/clipboard.test.mjs`; the Write browser tests are now 50.
- Left out: pictures inside pasted HTML (`<img>`) are dropped, not fetched; Word's own math (OMML on the clipboard) is not read; the copy carries no custom decker format, so a copy from another decker window comes back through its HTML (formulas and styles survive, citations and cross-references come back as their text).

## Before the switch

The browser tests run the pages in Chromium against `decker serve`. The three desktop
programs were also run for real (debug builds, a virtual screen, WebKitGTK, driven by
`npm run smoke` in each app; see `building.md`).

Seen working:

- **Write**: the window opens and the page loads without a console error; the sample
  document shows its page; typing goes through `invoke`, the word count follows (a push),
  Save from the menu writes the file; the dialog to open a document opens and closes.
- **Stage**: the three slides of the sample show on the canvas and as thumbnails; a slide
  is chosen, a text box added and typed in, saved to `presentation.toml`; the clipboard
  plugin writes and reads; the open dialog works; no console error.
- **Talk**: the presenter's window shows the current and next moment and follows the
  keys; the audience's window opens by itself, follows the presenter, and plays a video
  from the presentation's folder; a file outside that folder is refused (asset scope is
  empty at start and each presentation adds its folder in `open_audience`).
- Found and fixed: WebKitGTK cannot stream video from `asset://` (the media element ends
  "source not supported"), so `Screen.svelte` falls back to fetching the file and playing
  it from memory (a large video costs its size in memory).

Installer (one for the three apps, `npm run installer`; `building.md`, "The installer"): the Linux `.deb` is built and checked by `kit/installer/verify-linux.sh`. The Windows (NSIS) and macOS (dmg) packaging are **written, never run**; `building.md` has the first-run checklist for Windows. Still to do: signing (Windows, macOS notarisation), a real run on both, `installer.yml` moved to `.github/workflows/` at the switch, an AppImage/rpm if wanted, an Apple-event handler so macOS "Open With" works.

Not verified: Windows (WebView2) and macOS (WKWebView) builds; a real second screen
(full-screen audience window); installers (`tauri build`); the file dialogs past Cancel
(choosing a file); sound; the main-branch pointer and notes windows of Talk on real
hardware; the opening of a file by double click in a file manager.

## Languages and spelling (steps 1 to 3 of `language.md`)

- Step 1 done: the language of a block and of words in the model, `document.md` and Typst
  (with the region); commands to set it; no window yet.
- Step 2 done: `decker-spell` (dictionaries found in folders, the built-in English US and
  French, skip rules, suggestions, the word lists).
- Step 3 done: spelling in the session (`decker-session/src/spelling.rs`): per-text cache,
  `Delta::misspelt`, the calls `Suggest`, `ReplaceWord`, `IgnoreWord*`, `AddWordToDictionary`,
  `SetSpelling`, `Languages`; slides done later (see below).
- Step 4 done for Write: red wavy lines (`Call::Squiggles`, asked a moment after the pages change,
  for the pages on screen), the menu of a word (right click, menu key, Shift+F10), "Language of
  selection…" and "Language of paragraph…", the language and the spelling switch in the status bar,
  the document language with regions in the Document panel, the "no dictionary" notice with the
  folder (`Call::DictionaryFolder`). The browser tests (`write/e2e/spelling.test.mjs`) use
  `DECKER_CONFIG_FOLDER`; the Write browser tests are now 60. Not done: Stage's text boxes, F7.
- Step 5 done: languages through every conversion of `decker-convert` (LaTeX babel and polyglossia,
  Word `w:lang`, pandoc, Typst, PowerPoint) with one tested table (`languages.rs`).
- Step 6 done: small words (and, months, dates) in six languages, `starting_for(locale)` gives a new
  document its language and paper. Not done: a "Today" button.
- Step 4 done for Stage: the engine is shared by documents and slides (`Checker<Owner, Site>`), the slides delta carries `misspelt`, squiggles on the canvas and in the notes, the word menu (`SlideTextMenu`), language of selection, text box (`ElementAttrs.language`) and presentation, the status bar, F7 and Shift+F7; Stage browser tests in `stage/e2e/spelling.test.mjs`.

## The managers, Python, one file, and the days after

- The notation manager (View > Notations, Insert > New notation): `NotationSource` edits `notations.toml` section by section and keeps comments and order, the session changes entries as one step of undo each (`Call::Notations`, `Call::ChangeNotations`), a rename follows into formulas and acronyms (`Command::RenameNotation`), and a LaTeX preamble is reviewed (`Call::ReadPreamble`, `decker-convert/src/from_latex/macros.rs`) before its macros are added. Left out: a typeset preview, editing styles and languages, decker Stage.
- Browser tests in `write/e2e/notations.test.mjs`; the Write browser tests are now 45.

- Python, first steps: `decker host` over stdio, the script calls (`Hello`, `Batch`, steps with rollback, `Blocks`, `Selection`, `Settle`, markdown and block insertion, PNG, `Measures`, `PutPicture`), the JSON schema of the wire and generated Python types (stale tests on both sides), the package `kit/python` (`decker-kit`, 38 tests, matplotlib helper, examples). Left: macros menus, slide editing, PyPI. See `python.md`, "Done / Left".
- Notations per language: `symbol` and `units` by language with the file's default as fallback, the languages of the file edited in the panel (resolved by the place of use since 22 December).
- The notations library: a master `notations.toml` (`notations_library`) with insert, add, update, send, add missing, keep used; the library mechanism is shared with the bibliography (`decker-session/src/master.rs`). Write browser tests are now 56.

- Macros (15 December): Python scripts run from the Macros menu of Write and Stage on the open document (`decker.current()`), one undo step per run, rolled back on failure or Stop, output and traceback in a panel, consent once per document folder, editing paused while one runs. Slide editing from Python (`decker.Slide`, `Element`), `doc.works()` and `doc.notations()` read-only, three example macros. Python tests 38 to 52; browser tests Write +3, Stage +1. Left out: "Run file…", PyPI. See `python.md`.

- Detachable managers (15 December): Notations and Bibliography open in a window of their own by default and dock beside the pages with a button (and back); a window is a second window on the same session (`Call::Follow`, which replaced `SlidesFollow`; `Call::Tell` for "show the selection", "dock", "new entry"; `Event::Closed`). Layout: list left, form right from 640 px (`ManagerFrame`). Panels are declared in `ui/src/panels/panels.ts`. Write browser tests 69 to 76 (`managers.test.mjs`). Stage has no manager: unchanged. Smoke script not extended. Left: Outline, Review, Macros output and Inspector not detachable yet.
- One file or a folder (15 December): a document is a `.dkw` file and a presentation a `.dks` file (zip of the folder, history included), a folder still works; new crate `decker-container` (pack and unpack, working folder, lock, atomic save, changed-on-disk, recovery, sweep); host, `decker` command and Python take both; Save as converts file and folder; open and save boxes propose the right ending and filter; file types in the Linux, Windows and macOS installers (`windows.nsi` compiled, not run). Left out: incremental repack, macOS double-click by Apple event, "reveal working folder". See `architecture.md`, "One file or a folder".
- CI of the Kit (22 December): `.github/workflows/kit.yml` checks on Linux and on Windows built the owner's way (conda, Rust GNU), builds both installers, installs them, runs the smoke tests on the installed apps (Windows: WebView2 with msedgedriver, attached to a port the apps open only with `DECKER_DRIVEN=1`, `decker-host/src/webview.rs`; Write, its notation manager's window, Stage, Stage starting Talk, Talk with a video and a PDF) and keeps the Windows installer as an artifact. `kit/check.mjs` replaces the body of `check.sh` so Windows runs the same checks. Write's smoke test types with the system's keyboard and mouse after a save dialog, opens the `.dkw` by command line and by association. Errors are no longer silent: failed or unanswered calls show in the status bar and go to `logs/decker.log` in the config folder; Help, Copy diagnostics (`Call::About`, `Call::Log`). AltGr characters are never shortcuts.
- Windows bugs found by that CI (22 December): three app builds at once fighting for the same copied files (os error 32); the windows of the apps never showed the document's name (Tauri does not pass the page's title on; all systems); the checkout's line ends (`kit/.gitattributes`); a picture's name on a disk without capitals; versions brought back with `\r\n` (`core.autocrlf` of Git for Windows, now off in each document's repository); every `@preview` Typst import (`\typst.toml`); makensis from conda's `nsis`; doc examples that did not link with conda's compiler; an edit or undo right after a macro refused as if it still ran (on Linux too). Typing in Write: "nothing appears" was reproduced on Windows with the system's keyboard: a document just opened or made had no caret and no keyboard until a click on a page, and dropped what was typed; it is now ready at once, and a session puts words typed with no caret at the start. Also, Write's field no longer stays deaf after a composition that never ended (a dead key when the focus goes away).


- Stage inserts and arranging (22 December): every kind of element in the Insert menu (ready-made shapes as paths, video and GIF with their panel, Typst drawing, plot and code listing from starters, plan, references), slides made for a purpose (`AddPresetSlide`: plan, section, references), the slide number, date and footer put on the layout (`AddField`), the variables listed while a layout is edited and joined variables; the Arrange menu with forward and backward, spreading, "Align to the slide", quarter turns, mirrors, the format painter (`PasteStyle`), lock and hide (`ElementAttrs`), select all of a kind, Repeat (Mod+Y); the list of the slide's elements in the inspector; snapping off and a grid in the View menu; keep proportions in the place panel; F1 in Stage. Browser tests in `stage/e2e/inserts.test.mjs`. Left: connectors (the old editor had none), a chart from data other than the cetz-plot starter, the element's right-click menu, citing from the canvas, headers of sections in the sorter.
- Stage builds (22 December): the design is in `architecture.md`, "Builds: a slide click by click". The element's builds panel adds appear, disappear, move, turn and a colour of the text at the next click and opens each step to its fields (click, with or after the step before, seconds, delay, pace, rank, what it changes); the slide's timeline lists the builds click by click, and its ▶ plays a click in a preview through Talk's `Screen`. The timing of a click is reckoned once in `ui/src/slides/timeline.ts` (`timelineOf`). Left: the layered playback (moves glide instead of fading), reveal by paragraph, row or column and the `step` of a Typst element, dragging at a click, the ★ on thumbnails.
- Python slides (22 December): `add_shape`, `add_video`, `add_figure`, `add_table`, `add_outline`, `add_references`, `add_math`, `add_image`, and the builds `appear`, `disappear`, `move_to`, `color_at` (checked before sending, one step of undo each), `Element.steps`; the macro `curves_one_per_click.py`; `tests/test_builds.py` (3 tests).


- decker Talk presents (22 December): any PDF (pages drawn as SVG by hayro in the host, links, notes from `talk.notes.md` edited in place, Beamer's notes on the right half); pen, highlighter, eraser, undo, clear, laser in a toolbar that hides, seen live by the audience and never saved; white (W), black (B), freeze (F), back to where I was (R), overview (Tab, O), F1 keys; screens chosen and swapped (S), remembered per set of screens, one-screen mode (V); rehearsal timings per slide.
- Present from Stage: F5 and Shift+F5 start Talk on Stage's own session through a pipe (`decker-host/src/pipes.rs`), unsaved changes included, back to the slide where the talk stopped; Stage's own mode stays on Mod+Enter and when Talk is not found. Talk browser tests 9 to 16, Stage 32 to 33.
- Left out in Talk: videos in a PDF, PDF double-click registration, placing windows checked on real screens (the choice is unit-tested, the Tauri calls are not run here).


- Notations follow the language of the place of use (22 December): a symbol or acronym form in a French passage, block or text box prints the French one in Typst (`notation-in-language` reads `text.lang`: one definition per notation), LaTeX (`\iflanguage`), Word and PowerPoint (a table per language), pandoc (what differs written out) and the clipboard's HTML (notations written out, acronyms as words); the lists stay in the document's language. Tests per output (`decker-convert/src/tests_notation_languages.rs`, `decker-typeset/tests/notation_languages.rs`, pixel comparisons).
- British, Canadian and Australian spelling (22 December): SCOWL's `en_GB-ise` as `en-GB`, `en_GB-ize` as `en-GB-oxendict`, `en_CA`, `en_AU` built in (about 550 KB each), offered in the language lists.
- F7 and Shift+F7 in Write (22 December): the session finds the next misspelt word (`Call::NextMisspelt`), the window selects it and opens its menu; going round the end is said in the status bar.
- Properties easier to find in Write (22 December): a button in the status bar names what the caret is in that has properties ("Heading properties") while the panel is closed; F4 goes to the panel and back.
- Stage's status bar gives the slide's talk number and, when it differs, its handout number ("Slide 7 (handout 9) of 12"); a slide of the handout only and a draft are said as such (22 December).
- Steadier browser tests (22 December): Stage's double-click test read the caret after the first of six arrows when the session was slow (shown with a probe: 2 runs of 6 clicked "The"), now waits for each key; the find bar's closing is waited for; links are never opened by the tests (`addresses=keep`).
- Licences (22 December): `kit/deny.toml`, `cargo deny check licenses sources bans advisories` passes (yaml-rust replaced by yaml-rust2, serde off a yanked release, the advisories that do not apply listed with why); the installer carries `THIRD-PARTY-NOTICES.txt` written by `installer/third-party-notices.mjs` (crates, Typst packages, fonts, dictionaries, npm packages).

- Diagnosis (22 December): one log for Rust and the windows (`decker-host/src/diagnosis`, `ui/src/diagnosis`), a debug mode (Help, `--debug`, `DECKER_DEBUG=1`), Copy diagnostics, Save a diagnostics file and Record a problem in Write, Stage, Talk and the managers, `decker diagnose` and `decker doctor`, reports of panics offered at the next start, the F8 panel, the web inspector in debug mode; new crate `decker-shell`. The smoke tests run in debug mode and keep their diagnostics. Stage and Talk now say a refused or unanswered call. See `diagnosing.md`. Left: the inspector on macOS; pictures of a recording on Wayland.

- Builds that play (22 December): a slide with builds is typeset in layers (`Call::SlidesLayers`, `decker-typeset/src/slides/layers.rs`) and the windows animate them (`timeline.ts`, `LayeredSlide.svelte`): moves, growth, turns and colours glide with their pace, delay and order in Talk, Stage's present mode and the preview; previous does not replay; less motion is respected. An element comes part by part (`reveal`: paragraphs, rows, columns, the `step` of a Typst figure) from its panel, the file and Python (`element.reveal`). The canvas shows a slide at a click, where a drag sets the move of that click. ★ on the thumbnails of slides with builds. Footnotes keep one number at every click. Tests: `tests_builds.rs`, `timeline.test.ts`, `clickView.test.ts`, `talk/e2e/builds.test.mjs` (places at stopped instants), `stage/e2e/builds.test.mjs`. Left: dragging builds in the timeline.
- Slides from another presentation, files of layouts (`.dkl`) and the buttons of the design view (22 December): `architecture.md`, "Slides and layouts from another presentation"; `Call::{SlidesOverview, SlidesBring, LayoutsApply, LayoutsSave, CreateWithLayouts}`, `stage/src/reuseCommands.ts`, Python `insert_from`, `save_layouts`, `apply_layouts`.
- Stage, at the elements (22 December): a menu of the right button on the canvas; a Table menu, and the colour, width and alignment at the cell of the caret (which now stays in the table when the table changes); shape and crop of pictures (`SlidesPictureSize` measures one as Typst does), an ellipse being a true one in the pages too; the names of the sections in the strip of slides, to fold and choose them.
- Paths in Stage (22 December): drawn by hand or point by point, their points and handles edited on a layer over the slide (`ui/src/slides/paths.ts`, `PathLayer.svelte`); the commands `DrawPath` and `SetPath` take the points on the slide and fit the box around the curve (`decker-slides/src/edit/path.rs`).
- Known: a picture file that is damaged (not missing) stops the whole document or presentation from being typeset instead of being set aside: Typst gives no place for "failed to decode image" (found 22 December). Fixed since (`decker-typeset/src/damaged.rs`), and tried with PDF, SVG, PNG and JPEG files cut and scrambled along their length, up to the exported PDF (`tests/damaged.rs`).

- `decker mcp` (22 December): an MCP server over stdio for the assistant program of the person's choice (`kit/crates/decker-mcp`, 24 tools, both forms of the protocol, no SDK); reading, editing in one named step of undo, pictures, checks, versions; exports, macros and files outside are asked through the program or refused. When Write or Stage has the document open the tools run in the app, through a Unix socket or a named pipe: a line in the window shows the assistant, what it did, its questions, and stops it. The Edit menu now names the step Undo and Redo are about. See `docs/manual/src/assistant.md`, `architecture.md`. Not tried: the assistants' programs themselves, Windows' named pipe on a real Windows.
- `decker mcp` with builds and reuse (22 December): `reveal` in the fields of an element, `bring_slides` (slides or the look of another `.dks`, `.dkl`, `.pptx`), `look_of` in `create_document`, `layouts` in `export`; the link and the tools write in the log. Bringing slides cannot be proposed as a change to accept.
- Review of presentations (22 December): comments on a slide, an element or the whole, and changes that wait beside the slides until accepted or rejected (`decker-slides/src/review.rs`, `[[comments]]` and `[[proposals]]` in the file, the panel "Changes and comments" of Stage with a picture of the slide as it would be); the assistants' tools `read_review` and `comment`, `propose` for slides as for documents. Stage browser tests +2 (`assistants.test.mjs`). Left: comparing with a version, proposals of the design.
- Presentation outputs (22 December): the speaker's notes as a PDF to print, pictures of the slides (SVG, PNG), a Typst project, the notes beside a PDF for Talk (`--notes`), `decker info`; in Stage's File menu, at the terminal, in Python (`Presentation.export`) and for assistants.
- Journals and LaTeX (22 December): records for the AAS (`aastex`, typeset by a test) and EPL (`epl2`, class not at hand); names and years in the citations of MNRAS and A&A (the one MNRAS paper at hand goes from 18 to 17 pages against 14: the rest is figures that do not float); each author gets the institutions their marks name (`\inst{1,2}`, `[a,b]`), and a second `\affiliation` is no longer lost; `\index`, the `changes` package, `\hl` and acronyms are read; a journal's class and style shipped with a paper are kept in `latex/` and exported again.

- The first keys of a document no longer wait (22 December): Python is looked for when the macros panel shows it, and remembered; dictionaries are read on a thread of their own, the misspelt words following the first page (`decker-spell/src/shelf.rs`, `Speller::prepare`); calls that neither change the document nor depend on it skip the window's queue (`ui/src/backend/aside.ts`, with the rule for new calls). Budgets: `decker-host/tests/opening.rs`, `decker-session/tests/opening.rs`, and the "first key" of Write's smoke test. Left: exports and versions still wait their turn in the queue.
- A window that opened a document or a presentation could stay without pages (22 December, seen on Windows): what was pushed while one listener followed another was lost, Tauri's `listen` taking effect only after a trip to Rust. Each window now listens once for its whole life (`ui/src/backend/pushes.ts`).
- The second audit of use, its corrections (24 December): `docs/dev/audits/2026-12-use-2.md`. New and shared: `SidePanel.svelte` (panels that take the height they need), `scrolls.ts` (menus taller than the window), `dates.ts`, `InOrder.change` (what a field sends as a command takes the keyboard from it was dropped), `otherWords.ts` (other words for a command), `Call::FoundBoxes`, `Call::NextChange`, `CreatePresentation.locale`.
- A Typst export to be read (24 December): a second writer of the same source (`decker-typeset/src/source/{plain,readable}.rs`), its pages checked against decker's at each export (`alike.rs`), and imported back with its labels (`from_typst/exported.rs`). The end of a proof of several paragraphs is on its last line, its sign always of the font of formulas.
- Under the hood (24 December): the Source panel shows the Typst of the export too, marks what has the cursor and leads back to the page (`Call::SourceView`, `SourcePanel.svelte`, `sourcePlaces.ts`), and since the 25th the LaTeX (`decker-convert/src/latex/places.rs`); labels and index entries in the margin (`Call::LabelMarks`, `PageLabels.svelte`). The Typst export writes a length as it was given (`210mm`) when that is the same length, and names the fonts of the computer for the letters printed with them (`borrowed.rs`).
- Unsaved work stays on its computer (25 December): the recovery copies of documents and presentations that are folders are in `kept/` of the data folder, no longer beside the text, where another computer or a co-author was offered them and could drop them (`decker-container/src/kept.rs`, `decker-session/src/recovery.rs`). A renamed or moved folder is found again as a `.dkw` is; the work of a document that is gone is removed after 180 days.
- PowerPoint's styles (25 December): the colors of a table's style, in shades of the theme (`from_pptx/table_styles.rs`); the color of the words in a shape; the signs of Wingdings and Symbol, in Word files too (`symbol_fonts.rs`). A `tint` is reckoned as PowerPoint does. Found on the way with presentations of other programs: the number of the slide was printed as `{{number}}`, a variable decker did not have (it is `{{slide}}` now, filled in on a slide too in the layout's place for the number, and so is the text before a placeholder); the picture behind a master or a slide was lost without a word (it is an element at the back); subtitles did not have the look of the master's text; a table took the size of its first characters. Tried on 84 presentations of other programs: all are read and typeset.
- What a Typst package refuses (25 December): an error inside CeTZ or cetz-plot has no place in the source and stopped the whole document or presentation. The block is found by typesetting without some of them, and set aside like any other (`decker-typeset/src/blame.rs`).
- Real papers (25 December): 52 of 52 papers of arXiv are typeset, with 33 formulas that have a problem and 63 commands not known; 33 of 45 are as long as the original, within a page or a tenth. How to run them is in [building](building.md); the shapes that stopped decker are in `kit/tests/outside/papers`, checked at each push.
- The command line has what was missing (26 December): `decker copy` (slides or layouts of a presentation into another), `decker pack` and `unpack`, `decker notations --to` and `--import`. A command that changes a `.dkw` or `.dks` file opens it as an app does, with its lock, and leaves it as it was when anything fails (`decker-cli/src/place.rs`, `change`). In Python `import_notations` and `save_copy`. Assistants have `bring_slides`; a tool for the macros of a paper did not fit in what the tools may take to describe (58,500 letters), and `set_notation` does it one by one.
- EPL with its class (26 December): `epl2` numbers no heading, has no starred one, clashes with `\vect` and with a table of contents, so what was written from the template alone did not typeset. The record says so now (`bare_headings`, `preamble`, a third hole in `people`), and a whole test paper is typeset with the class of 2006. The journal's BibTeX style, `eplbib`, was not at hand: its entries were never seen. Found on the way: an abstract written `\abstract{…}` was lost (A&A, JHEP, EPL and some articles), and a preamble that gives headings another look (`\renewcommand{\section}…`) lost them all.
- A presentation in a folder changed by a command while Stage has it open (26 December): `decker copy` refuses when unsaved work of the folder is kept; notes or source typed less than a pause ago hold the reading of the files back (`Call::FieldHolds`), so that the window asks instead of giving the words to another slide.
- Slides brought from PowerPoint look more like themselves (26 December), after a look at 84 real files beside LibreOffice's pages: gradients of two colors, numbered lists, the look of each level of a list, rows of a table as high as their text, a slide with its own background over a master with a picture, colors seen through, objects of other programs. The first three are new in Stage too, and ask for `format = 4`. Found on the way: a slide table written by hand without `columns` lost all its words; its rows say how many it has now.
- The third audit of use, its corrections (26 December): `docs/dev/audits/2026-12-use-3.md`. New and shared: `ImportNotice.svelte`, `order.until`, `cards.ts` (the keyboard stays in a list of cards), `Input::Begin`, `stand_in` (a font of the same kind for one that is missing), `fitted` (the words of a Typst element take lines), elements selected inside a group.
- The numbers of a chart in the panel (26 December): a table for the charts read from Office files and for those of the new command **Chart** (Stage, and the drawings of Write; also a chart in a block of Typst), with rows and series added and deleted, colors of the theme, and cells pasted from a spreadsheet. It reads and writes the three lists at the top of the source (`slides/chartSource.ts`); a series changes the drawing too (`slides/chart.ts`). The sources both sides must agree on are in `from_pptx/charts/samples`: the import writes them, the panel changes them, and a test has Typst draw what came out. New for every Typst element: `theme.accent` and the other colors of the theme.
- A change with the same date and the same size (26 December): what someone else wrote in a file of a folder, in the same step of the clock as what decker had read or written, was not noticed when its length was the same, and the next save erased it. What the file holds is compared too (`decker-session/src/written.rs`), for documents, chapters, presentations and libraries.
- Transparency and full gradients (26 December): a color of which a part is seen (`accent/40`), pictures too (`opacity`), and gradients of up to six colors, along a line or in circles, in Stage, in the PDF and both ways with PowerPoint. From PowerPoint also the fills and lines of the theme's shape styles, and the layouts that swap the light and dark colors of their master, whose white text came out black.
- The same for a `.dkw` or `.dks` file (26 December): before a save, the list at its end, with the checksums, is compared with that of the file as read or written here. And undoing a change of the bibliography or the notations is refused when someone else changed the file since: it wrote the whole file back.
- An app that the system ends (Quit in the Dock of a Mac, a computer that shuts down) keeps what was typed a moment before (26 December): it closes what is open as it ends (`keep_work` in `decker/src/shell.rs`); up to 15 seconds were lost. `decker host` ends 10 seconds after a script that closed its side and reads nothing.
- Lists in cells, signs, heights, and text from the right (26 December). A cell of a slide table is still one text: a line of it that starts with a sign (`•`, `–`, `→`…) or a number and a space is a point, an em space before it a level (`decker-slides/src/cell.rs`). Enter counts on, the lines of a point stand under its words, and in PowerPoint each is a paragraph with its bullet. A paragraph may have its own sign (`mark`), a table the heights of its rows (`heights`, shares; a row still takes what its text needs). The alignment of a paragraph and the height of a text are optional now: before, "left" and "top" were the same as saying nothing, so that a text of a centered placeholder or of a shape could not be put on the left, and slides came from PowerPoint centered. A paragraph whose first letter is Arabic or Hebrew is written from the right: a spot of the page says which way it goes (`Spot::rtl`). The texts of a theme whose slides are covered by a picture keep their color: what is behind them is the picture, not the background.
- Citation keys (26 December): the standard pattern has a word of the title (`roe1981approximate`); a key that is taken gets the next telling word of the title, not a letter; keys are made in one place for the form, imports, DOI and PDF (`decker-science/src/bib/patterns.rs`). Before keys are made again decker Library says where they are cited in what is open, and a document can follow in one step (`decker-host/src/manager/citing.rs`). An entry can be kept beside another of the same key in a document. Found on the way: an entry given to a presentation that had its key for another one was cited as that other one.
- Shapes, diagrams and charts of PowerPoint (26 December). A paragraph has a direction (`rtl`, "Text direction" in the panel): that of the file, its own or of its placeholder and master, wins over its first letter, and a cell keeps it as a mark that is not seen (U+200F). Fifty more ready-made shapes are drawn, callouts, stars, braces, pies and bent arrows among them, and the free ones with their arcs and all their paths (`from_pptx/{pen,drawings}.rs`): a shape whose paths are not filled and outlined alike becomes a group. They are turned over when the file says so, which no path was. The words of a SmartArt shape that stand beside it or are turned on it are a text of their own (`dsp:txXfrm`). The values written on the bars and the lines of a chart are written, and follow its table (`write-values` in its source, which the panel keeps with the series). Compared with LibreOffice's pages; PowerPoint itself was not at hand.
- The arXiv papers whose export LaTeX refused (26 December): of 11, one stopped at a footnote in the title of `llncs`; the record of a journal says now how its class takes one (`title_note`, `title_note_text`), which IEEE, APS, ACM, AMS and Elsevier's classes lost without a word. A picture kept in PostScript goes to LaTeX as it is when nobody made its PDF. The others are not decker's: three bring an old `acmart.cls` that stops with the `hyperxmp` of this TeX Live (their own source does too), three name a class that is not here, two have drawings in TikZ to typeset first.
- Captions and credits of pictures (26 December): a caption, a credit, a license and a link belong to the file of a picture (`[[pictures]]`), printed or not at each place, in both apps; a list of the credits in a document, a slide of them in a presentation; both ways with Word, to PowerPoint, LaTeX, Typst and pandoc; what a photograph says of itself is offered (`docs/dev/architecture/pictures.md`). Found on the way: a cropped picture on a slide was drawn past its box, and a caption sat on the lower edge of its box.
- Fields about a picture (26 December): what was typed in "Caption", "Credit", "License" or "Link" was lost when the answer to the change before arrived meanwhile (it put the old words in the field, and the browser then said that nothing had changed), and Ctrl+S in the field saved nothing. They keep what is typed until it is sent, and send it before a box is ticked, a save or an undo (`Unsent`). In Write, "Show credit" right after a caption no longer brings the old caption back. The other fields of the panels followed, see below.
- The other fields of the panels (26 December): the same losses, shown first by a test of each kind of field. Ctrl+S in a field saved nothing in any of them, "Undo" of the menu could not be chosen, a late answer took the characters of the fields of a slide and of tables, and the second of two quick changes of a reveal, a build or two pages of a citation undid the first. All keep what is typed now, by an attachment on the field (`document/kept.svelte.ts`), the cells of a chart and the name of a section in the strip too (`docs/dev/architecture/apps.md`).
- F4 and a click right after it (27 December): the key waits for what was typed before it to be known, then looked at where the keyboard was: a person who had clicked in a field of the panel meanwhile was sent back to the text, and what they typed replaced the citation selected there. A click in the panel after the key now settles it (`WayBack` in `commands/panes.ts`, both apps). In Write the key could also leave the keyboard nowhere, when the field it went to was drawn anew just after: the panel is followed while it fills, as in Stage. Both found by running the tests of the fields fifty times. What was typed right after the key in a field of a panel still went in that field, until the session had answered: the text has the keyboard from the moment the key is pressed (28 December), and holds the letters until the key is done.
- Arabic as it is printed (26 December). decker's font of code has Arabic, each letter as wide as the others, and Typst took it for want of another. It is no longer said to have it (`told` in `decker-typeset/src/fonts.rs`), so that a font of the computer made for reading is borrowed; without one the font of code lends its letters, which is said (`typeset.letter-spaced`). In code it stays, also in the Typst export, whose rule leaves code out. The sign of a list stood above its line, Arabic being higher than Latin: the lines written from the right have one height. A slide table can start at the right (`rtl`), both ways with PowerPoint.
- The numbers of charts read from Office are written as Office does (26 December): commas, zeros at the end, currencies, units, thousands and millions, on the axes too; single points have a value or words of their own, which stay with their rows in the panel.
- Shapes of PowerPoint, further (26 December): the words of a shape are in the part of it the standard says (`area`), so those of a triangle or an arrow no longer leave it; a picture is cut to any outline, with the line and the words of its shape over it; arcs, free paths and connectors with corners or curves have their arrowheads, at one end or both ("Arrowheads" in the panel). The guides of a free shape are computed. The standard has the top and the right of the text of a pie the wrong way round; decker has them right.
- Leftovers of the importers (26 December). Word: shapes drawn by hand are drawings, their words kept; the kinds of charts of Office 2016 are drawn from their numbers, except maps of regions; EMF and WMF pictures are made SVG, in PowerPoint files too (checked beside LibreOffice on some forty files, and with 1500 damaged ones). PowerPoint: a picture repeated in a shape or behind a slide is repeated. LaTeX: the notes of a title are read as `acmart`, `amsart` and `elsarticle` write them; a drawing in TikZ is typeset at the export, or a problem says why not. A block turned sideways inside another stopped the whole document: it turns with it. In Stage, the words of a new ellipse, triangle, star or arrow stay inside it.
- Notations with a prefix (27 December): `blq.thickness` was accepted as a name and refused by Typst in every formula. The module of each prefix (`NotationSet::to_typst_files`) is now given to Typst, for documents and slides, and written in a Typst project; in a formula field, the name is completed after its dot without its prefix being written twice.
- Charts and drawings in PowerPoint files (27 December). A Typst element was a dashed box there. A chart, imported or made by the command Chart, is a chart of PowerPoint with its numbers in a workbook; another drawing is a picture, SVG with a PNG beside it. Both come back as the same Typst element, and a chart changed in PowerPoint with its new numbers. A row of a chart whose cells are all empty is no longer lost when a file of Office is read.
- Sizes no page can be made with (27 December). A `presentation.toml` that did not say `width` and `height` had slides of 3 × 3 points: they are 16:9 now, and an element with no `rect` is where its placeholder is, else where a new one is put. A number in a file written by hand that cannot be used (0, negative, not a number, a build at the four billionth click, which would be as many pages) is put right as the file is read, and Problems says what was used instead: slides in `decker-slides/src/format/limits.rs`, the layout of a document in `decker-layout/src/limits.rs`, the widths of figures and columns in `decker-doc/src/format/limits.rs`. The same number sent by a window, a script or an assistant is refused. Elements never seen, outside the slide or with no size, are one line of Problems with their number, whose button selects them slide by slide.
- Typst code that does not end (27 December). `#range(1000000000000)` in a formula of a document from anybody took all the memory and closed every document. Code that is not known to end from reading it runs first in a process of its own (`decker typesetter`), with a limit of memory, and one of time that the person can lift; what is stopped is left out and named under Problems ([how](architecture/own-code.md)).
- Second audit of the looks (27 December, `docs/dev/audits/2026-12-looks-2.md`): the four apps measured in six views, the smallest window, 200 % and words as long as German ones among them. Fixed in Write and Library, the most serious first: the box Regenerate keys failed when two open documents had the same name; the table panel's buttons ran out of it; an address to agree to was cut. Then in Stage and Talk: Tab stays in every box over the window (`keepTab` in `parts/dialog.ts`), a locked element has a padlock and no handles, the cells of a chart are as wide as what they hold; `e2e/looks.test.mjs` of each app keeps it so.
- From the course of 145 slides moved to decker (27 December): a slide has the same number on the screen and on paper, a slide of the handout only a number between two others ("12.1"), and the two can still count apart (`slide_numbers`); the space around paragraphs and between lines, for a paragraph and for a placeholder, both written to PowerPoint; tall formulas in a line of a slide no longer touch the lines around them; dashed, dotted and dash-dotted lines. All ask for `format = 5`. A slide brought from another presentation keeps its formatting when there is no layout of its name here, and the person is told. Then: PowerPoint files show the numbers of the PDF, written as text when slides are hidden, since PowerPoint counts those too; a formula in a slide's text can be displayed, and part of a formula takes a color, the theme's too (`#theme.accent`, `decker-slides/src/formula_colors.rs`), from the panel (`slides/formulaLooks.ts`). Handouts on A4 paper with 2, 4 or 6 slides a page and lines for notes (`decker-slides/src/sheets.rs`, `on-sheet` in the template). Python on slides: a text or a shape is written in Markdown (`markdown`), any field of an element or a slide is read and changed as `presentation.toml` writes it (`fields`, `change`, on `SlideFields` and `ChangeSlideFields` of the host), a picture is replaced in place, `find`, `replace_all`, `move_section`, `add_entries`, a plot at the size of its element, a language for a new presentation; a file the script has open already is given again, not refused. What Typst says of a formula names what was typed (`unexpected argument “z”`, `decker-typeset/src/said.rs`). The panels: a change made before the last one was answered no longer undoes it, for columns of tables, slides and paragraphs (`slides/sentChanges.ts`).
- The lines of a slide are as far apart as their font wants (27 December), as in PowerPoint and Word: 1.2 times the size of the letters in Fira Sans, 1.22 in Calibri, 1.15 in Arial. They were 1.3 to 1.45 times, and long texts brought from PowerPoint went past their slide. The distance is read in the file of the font (`decker-typeset/src/leadings.rs`) and written beside it in the source; the usual layouts give each point of a list 8 points above it. **Shrink to fit** goes down by the steps of PowerPoint, the lines a little closer, and takes the first that fits (it made a long text smaller than it had to be); the export says the size reached, without which PowerPoint shows the text in full until somebody types in it.
- A text of PowerPoint shrinks to fit when only its layout or its master says so (28 December). After an import, decker compares the size such a text comes to here with the one PowerPoint had saved (`from_pptx/fitted.rs`), and names the slides where they are more than one step apart: the fonts are then not the same.
- A size for the slides in the window (27 December): **Slide size** under Presentation, by name or typed. What is on the slides, the layouts and the themes is scaled with it, as slides brought from a presentation of another size are (`ResizeSlides`, `decker-slides/src/edit/resize.rs`), in one step of undo; the levels of lists and the space around paragraphs too, which were left out for slides brought in. In the source, `width` and `height` still change nothing else.
- The windows for a tester who has only a shell (28 December): `kit/apps/trial`, one command and some thirty verbs, for the second round of [trials](trials.md). `decker serve --windows` says on standard output when a page asks for the window of a library, which it refused before.
- What the first trials found (28 December): dotted cells and a place for the caption while a table is written (`geometry/cells.rs`, `PageTable.svelte`), and a column with nothing in it is six letters wide; a double click takes a number whole; **Ctrl+Shift+N** works from the speaker notes; what **Receive changes** says scrolls into sight; Escape takes back the @ that **Insert, Citation or cross-reference** typed. From the second round: **F4** where nothing is selected no longer takes the keyboard away from the text, nor does a click in an empty panel; a table shows its panel from its caption too; in the library, a field reached with Tab stops above **Save**, and the filter **No summary** is now **PDF without summary**, which is what it counts.
- The rest of what the trials found (28 December): a new chart is as large as its box, and stays so when the box changes (`frame.width` and `frame.height` in the code of any Typst element), and its axis ends on a mark past the highest number; a new element has its place on the slide at once, with "Drawing…" while its packages are read. A table in a Word file has columns as wide as their contents unless widths were set (`docx/column_widths.rs`): they were all equal. The message after an export has **Open** and **Show in folder**, in the library too. The list after **@** says how to have papers to cite when there is none. In Stage, a letter typed after **F4** or a click in a panel without a field goes to the slide, as in Write. And the brief to give a tester, in [trials](trials.md#what-a-tester-is-given).
- Home, End and the arrows up and down right after fast typing (28 December): they asked the pages where the line ended, and the pages did not have the last letters yet, so the caret stopped before them ("Loads", End, " tried." gave "Load tried.s"). The session now shows the letters first, and what is typed next waits behind the key ([how](architecture/typing.md#a-long-document-in-two-steps)). A click right after typing had the same fault in Stage, and waits too. `tests/late_pages.rs` and `e2e/late_keys.test.mjs` press everything at once and compare with the same keys pressed slowly.
- From the thesis of the second round of trials (28 December): End inside a paragraph drew the caret at the start of the next line, and so did a click right of a line; before a citation with words of its own ("see also [4]") the caret was drawn after the words; Problems opened again at every change after it was closed (the status bar has the number of problems now); Ctrl+F in the source opened a second search bar. The width typed in **Slide size** was lost when the answer to an earlier change came, and Enter then did nothing.
- From the paper of the second round of trials (28 December): Tab went from **Find** to **Show in title block**, and from an author's name to the button that removes the author, so what was typed next pressed the button. Fields come first now, in both apps; `e2e/tab_order.test.mjs` walks through the panels, the forms and the find bar with Tab and fails when a button that removes something sits between two fields. Removing an author says who is gone. After **Replace**, the letters selected were those of the old words, one too many or too few, and typing took them away: the caret is behind the new words, and a selection keeps its letters when a panel or an assistant changes the text before it (`open/follow.rs`).
- A field of `presentation.toml` that decker does not know no longer keeps the talk from opening (28 December): it stays where it is, goes with its slide or its element, and Problems names it, as in documents (`decker-slides/src/format/unread.rs`). What an assistant or a script asks for by a wrong name is still refused.
- The rest of what the paper and its talk found (28 December). The talk: **O** shows the overview with the audience view on; a credit under a picture makes the picture smaller and keeps its proportions, and one in the corner stands above the slide number; before the first section, no entry of an outline is gray; a new talk has no title, so that the first slide says "Click to add a title"; the sign of a point that is one displayed formula is at its middle. What is chosen for a PDF is saved with a file that was saved, without a word: it travels with the file, and a saved talk stays saved. The pages: the place of a table's caption moves beside the table when a heading is right above it; the box of a formula holds what its notations print, which Typst marks with the places of their definitions (`geometry/read.rs`). After **@**, a space goes on to another word, papers are found by their title, and `@fig:tray` finds the figure whose caption says "tray"; the labels decker gives have two words, without "the" and "of". The notations a library lacks are sent in one go. A document chosen as a library is refused by name. **Save as** proposes the name of the file, and the name that signs is in the settings file, the same for the four apps.
- Enter right after the words typed in the find bar (28 December): on a slow machine the bar opened only once the session had answered, and an Enter pressed before that was lost, while the letters were kept. The shortcut of a command that looks at nothing (`atOnce` in `commands/registry.ts`) no longer waits, in Write and in Stage, so every key goes to the bar. The bar says nothing of words still looked for; it said "No results". And "Not in library" is a badge among the notations too, as in the bibliography.
- Enter and Tab right after **Ctrl+Shift+P** (28 December) were lost in the same way, in Write and in Stage. The command palette opens at once too. It looks up again what can be done when the session has answered; an Enter pressed before that closes it and waits, and what is typed next goes where the command leads (`whenKnown` in `document/order.ts`, `e2e/palette.test.mjs`). In Stage the find bar opens before the window has the whole presentation, which it does not need.
- The windows have a content security policy (28 December): only the scripts that come with decker run, and nothing is asked of the network. The browser tests and the smoke tests fail when a page is refused something it needs ([how](architecture/apps.md#what-a-window-may-load)).
- The same for every shortcut (28 December). What was typed right after **Ctrl+Alt+X** (index entry) replaced the selected words, and what was typed after **F1** went in the text behind the box; Enter, Tab and Escape were lost after the shortcuts of a link, a comment, a formula, the PDF export and the settings. All keys are held while a command is waited for, then pressed again on what it opened, and dropped when it could not open ([how](architecture/apps.md)). Enter right after `@smith` takes the work from the list, which may come later. A click in the source goes to its block before a find asked for just after it, and no longer after, which took the person away from the find.
- The empty title of a slide says **Click to add a title** with the caret in it too (29 December), until something is typed. A new presentation opens with the caret there, and once it had come, nothing told what the empty box was for.
- Notations in decker Stage (28 December). A talk read its `notations.toml`, but nothing in Stage could change it: decker Library answered that Stage "does not support it yet", and a name only the paper had said "unknown variable". Stage has the manager Write has, in its window or beside the slide: new, rename (the formulas, texts, notes and layouts follow), import from LaTeX, insert, to and from the library, and Undo takes back the file with the slides. A slide or a box can list the symbols the formulas use (`type = "symbols"`, which asks for `format = 6`), a table in PowerPoint. A name that nothing defines says so, in documents too, and what to do. Python (`notations`, `import_notations`) and assistants (`edit_references`) do the same for a talk.
- The questions that come after a shortcut without "…" (29 December) have the keys pressed next too. Enter right after **Ctrl+W** or **Ctrl+Q** went in the text the question was about, and Enter right after **F7** replaced the misspelled word instead of taking the first suggestion. Presenting (**F5**, **Ctrl+Enter**), **Ctrl+Y** in Stage and the name asked before the first suggested change are the same. The browser tests now press letters after every shortcut found in the sources.
- The layout settings for a thesis, walked through as someone who opens them for the first time (29 December). The three headers of left-hand pages show only with **Two-sided**, without which they did nothing (`needs` in `document/fields.ts`). An empty field that decker fills itself says **Automatic**, and **Math font** offers the two that come with decker. The panel of a cross-reference shows what it is to ("Equation (3)", "Table 3") where every one said "Figure 3". The palette finds the panels by "math font", "running head" or "section language". The walk of the looks has a thesis.
- Escape right after **Ctrl+Z** was lost while one edits the points of a curve in Stage (29 December): the tool is a drawing (SVG), which the keys held back did not know as something that can have the keyboard.
- What two teachers' trial of an exam paper found (28 December). A LaTeX export without a journal's class has the headings, lists, notes and captions numbered as the layout says, and its headers and footers (`latex/styles.rs`); a watermark and end notes are left out with a warning. The page number stays in the center of the foot beside a text at its left or right, and `first_page_header` prints the header on page 1. `decker typeset` still writes the PDF of a document with errors, then ends with exit code 1. Python has `doc.layout`, `doc.set_layout` and authors in `doc.set_metadata`, and a program that knows more than the package is accepted (`_match.py`). The manual lists every layout option on one page, which a test compares with the layout's own (`decker-layout/tests/manual.rs`).
- A reference to a figure or a section that a tracked change removes is shown struck, with the number it had before the changes (28 December). It was "Table –". The list after **@** no longer offers what is removed. What **Receive changes** says waits for you no longer counts the changes you proposed yourself.
- The exports read like the PDF (29 December): LaTeX and Word differ from the pages only where their format forces it, and the export then says so. In LaTeX the affiliations of an Elsevier paper keep their commas, a cross-reference has decker's words and brackets ("Section 2", "Equation (2)": `latex/references.rs`), the text that goes on after a formula, a list or a quotation is not pushed in, and paragraphs, formulas and figures are spaced and counted as on the pages. Word and PowerPoint print citations and the list of references with the library Typst uses (`decker-typeset/src/works.rs`), so the style is that of the PDF; what is between two entries is a link in the Word file, by which its import knows a range such as `[1]–[4]`. LibreOffice, which joins the runs around a citation, no longer makes the import lose words of the sentence. The Elsevier, IEEE, APS, AAS and AMS layouts push in the first paragraph under a heading, as their classes do, and Elsevier, Springer, A&A and AMS by the width of the class. `tests/outside/run.sh alike` compares the three. The PDF of the speaker notes has the slides that are only in the handout too: they had notes that were printed nowhere.
- Solutions in a document (29 December), the first of the four steps for exam papers. `::: {.solution}` holds the answer to a question, several blocks of it if need be, and no file made of the document has it, nor its pictures, the comments on it or its numbers, unless one asks: `--solutions show`, a box in the PDF options, `solutions = "show"` at the top of the file (`decker-doc/src/solutions.rs`; every export starts from `Document::as_printed`). What a solution numbers is counted apart, S1, S2…, so that the paper and its key number everything else alike; LaTeX and Word do the same. A block is now inside another at any depth (`nesting.rs`), where one level was kept before: a solution with two paragraphs in an item of a list lost the second. Pasting or inserting a block in a theorem no longer cuts it in two, and Word numbers a list inside another block by itself.
- A co-author, a character style or the address of a link with a bracket or a `$` in it ("Ana [Lab") no longer changes how the text around it is read (29 December). The reader looked for the end of a caption, a note or a link in there too: a picture could come back as words. It steps over them now (`decker-text/src/markdown/brackets.rs`); the random texts of the tests have such names.
- Bold, italic and the other styles at a caret (29 December). The help said "or type in bold", but **Ctrl+B** without a selection did nothing in Write; in Stage it worked, and came back when the caret did. Now what is typed next has the style until the same key is pressed again or the caret moves, in both, and the button shows it on (`caret_style` in `decker-session`). Letters typed inside bold words were plain in Write: they are bold too, and what is typed after a link is not part of it. The buttons ask for `StyleChange::Toggle`, which goes by the first letter selected, so that bold can be taken back from a chosen element of a slide.
- The panel Document and layout folds its groups (29 December): **Page** and **Text** are open at first, the ones left open are remembered, and a folded one with something else than the template has a dot. The palette goes to the field its word is about, even when the panel is open already. **Left-hand pages** is a group of its own; **Indent after headings** shows once the first lines are indented; **Math font** lists the math fonts decker has and those of the `fonts` folder, and a font that is not there says so under its field. The fonts of the computer are still not used, so that a document prints the same everywhere; the manual said otherwise of the math font.
- A paste while something else is copied (29 December) left an error nobody handled in the page, and pasted nothing: the browser refuses what it listed a moment before ("Clipboard data has changed"). The clipboard is read again. A copy that the system refuses is said, and a cut then leaves the words where they are.
- **Line spacing** took nothing under 0.8 (29 December), though 0.65 is usual and the journals set 0.526 to 0.75: the default could not be typed back. The field takes what a file may say, from 0 to 10, with three decimals. A test types in its field every number the templates set.
- The programs that keep the passwords of git ("credential helpers") start in a new empty folder (29 December), no longer in the one decker was started from, whose settings `git` would obey (`decker-history/src/keeper.rs`).
- Named values (29 December), the second step for exam papers. A number is written once in `values.toml`, with its unit and its significant figures, and formulas print it: `val.D1`, or `num.D1` without the unit (`decker-science/src/values/`). decker puts the number in the place of the name as it writes a formula for Typst (`write/math.rs`) or a document for another program (`Document::with_values`), so no exported file has a name, nor a value that nothing prints. The list is under the notations in Write; Problems says which name has no value, which value nothing uses, and which was typed outside a formula. `--values values-B.toml`, the PDF options and `export_pdf(values=…)` print the same document with other numbers; Python computes them with `set_value`. Two people's changes are merged value by value. A notation named `Re`, `Pr`, `Ma` or `Nu` whose symbol is typed the same prints upright (`Re` was ℜ). What only solutions left out cite or use, an entry of the bibliography, a notation, an acronym or a value, is in no exported file either (`decker-doc/src/left_out.rs`, `Cleaner::of`), and a footnote in a solution is counted apart (S1), and an entry only solutions cite is numbered last, so the paper and its key keep the same numbers in the PDF, Word and LaTeX.
- **Math font** also proposes the fonts for formulas installed on the computer (29 December), those with a `MATH` table. They are still not used as they are: the one chosen is copied into the `fonts` folder first, and the choice is made only once the copy is there. The files are looked at once in the life of the program (`computer_fonts.rs`), when the panel first opens.
- Editions of a document (29 December), which take the place of the option for solutions. Any block has tags (`{only="internal"}`, or `::: {only="internal"}` around several), an edition of the title block (`[editions.internal]`) shows some of them and may have its own file of values, and what has only other tags is in no file (`decker-doc/src/editions.rs`: every export starts from `Document::in_edition`, then `as_printed`). A solution has the tag `solution`; `--solutions` and `solutions = "show"` are gone, `--edition key` and the choice **Edition** are in every export. What a tag numbers is counted apart, with its letter (`ApartParts`), in Typst, LaTeX and Word. In Write, **Only in** gives the selected blocks their tags, and **View, Edition** dims what an edition leaves out. Two people who put one block in different editions choose; Problems names the edition for each reference to what it leaves out.
- Two small faults of the panels (29 December). A choice made in Properties while F4 was still opening it could be dropped (`order.ts` keeps it now). In the first three seconds of a panel, **Tab** out of a field whose change redrew the panel went back to the first field (`panes.ts`).
- Answer spaces and answer booklets (29 December), the third step for exam papers. `::: {.answer lines="6" points="2"}` is the room for an answer (`decker-doc/src/answers.rs`), and `answers = "booklet"` or `"none"` in an edition prints the spaces alone or not at all. The booklet is made from the document, before any export sees it (`booklet.rs`): it keeps the numbers of the paper, and what nothing in it needs is in no file, a reference that only the questions cite included. On the pages a question goes whole to the next page with its space (`decker-typeset/src/write/keep.rs`), and so does a heading with its figure when the layout says `keep_figure`. LaTeX and Word draw the same spaces. Problems names a question without a space when others beside it have one. The words "Exercise", "Problem" and eight others were in English in every language; they are translated, and an exercise that comes back from LibreOffice is still one. Two paragraphs of different editions are no longer joined by Backspace, Delete or a cut: the window says why.
- Exams made from a bank (29 December), the fourth step for exam papers. **New exam…** makes a document with one question and the editions Questions, Answers, Single booklet and Key (`decker-session/src/exam.rs`). **Questions from bank…** copies questions from another document (`decker-doc/src/questions.rs`, `decker-session/src/open/bank.rs`) with their solution, answer space, pictures, values, notations, definitions and entries; what clashes gets another name, and it is one step to undo. A value can be computed from others (`compute = "pi * D^2 / 4 * U"`, `decker-science/src/values/compute.rs`): a small calculator, without units, so that simple answers need no Python. **New variant** makes `values-B.toml`, which now holds only the numbers that differ, and an edition of each copy for B (`open/variants.rs`); its letter is an ordinary value, `val.variant`. In Python: `create(exam=True)`, `questions`, `insert_questions`, `add_variant`, `set_value(compute=, file=)`. The title of a file's properties prints the numbers of its values, where it had an unreadable mark.
- The total of an exam's points, and a check that its copies agree (30 December). `$val.points$` prints the points that the edition shows, added up (`decker-doc/src/points.rs`): it is a value that decker makes from the document as it writes a file or the pages (`OpenDocument::for_file`, `options_on_pages`), unless `values.toml` has one of that name. **Points total** inserts it, and the document panel says the total of each edition. Problems says which question has no points while others do, which is not in all the editions of a variant or has other points there, and which solution a key leaves out (`check/exam.rs`).
- Editions of a presentation (30 December). A slide has tags, as a block of a document has: the four visibilities became `only = ["talk"]`, `["handout"]`, `["draft"]` or nothing, and a presentation can have editions of its own beside the talk and the handout ("Short", `[editions.short]`). **Show in** sets the first four, **Only in** the tags. The strip draws pale what the edition seen leaves out, decker Talk presents any edition and changes it during the talk, and every export asks which one, in the window, on the command line, in Python and for assistants. The leak test found that the notations and the bibliography entries of a slide left out, a draft included, went in the Typst project: they no longer do. The format of `presentation.toml` is 7; `visibility` is not read any more.
- Long documents (30 December), from writing a thesis. Equations one under the other line up on their `=` and can share a number, 2.21a and 2.21b (`decker-doc/src/equation_row.rs`); what is only in some editions has rows of its own, and never moves a letter in the text. A figure can go at the top or the foot of a page or on a page of its own, and each panel has its width. `decker typeset --chapter` lays out the chapter alone while no other file has changed (`decker-session/src/open/last_build.rs`), but not in an edition that leaves something out, whose pages are others. The pictures of a Word file are painted together, those left out never.
- One model for editions (30 December). Tags, editions and the question "who reads this?" are in one place for documents and slides, `decker-doc/src/edition/`: several tags on one thing mean any of them, and a thing inside another needs what both say. So a solution with a tag is in fewer editions than either, where it was in more. `[tags.solution]` can change the letter S, an edition of a presentation prints its own values file, and Problems has one set of checks for both. The session sends which slides each edition has and their numbers, and the windows no longer work them out. One guard looks at the result of every change to a document, and refuses one that would show a block to other readers (`edit/guard.rs`).
- Every file is made from a `Printed` (30 December). An exporter took a document and had to remember to leave out what its edition hides, then the notations, the entries and the pictures that only the hidden parts use. It now takes a `Printed<Document>` or a `Printed<Presentation>` (`decker-doc/src/edition/printed.rs`, `decker-slides/src/printed.rs`), made once from the edition, the values and the chapter, and one that forgets does not compile. The talk and the handout are made this way as any edition is. `decker typeset --chapter` is fast for the edition last built, whichever it is, and the commands have their own test of the ways out (`decker/tests/ways_out.rs`).
- One **Only in**, and one question at a time for a PDF (30 December). Stage's **Show in** is gone: Talk, Handout and Draft are ready made beside one's own tags, and a slide with nothing chosen is everywhere. The PDF box of slides asks for the **Edition** and for the **Pages** (a slide, a click, several slides, with notes), and so do `decker typeset` (`--per-click`, `--with-notes`, `--per-page`, no longer `--of`), Python and the assistants; the usual edition follows from the pages. A deck always has a choice of editions, so every export of it asks. The PDF check looks at the edition chosen. While an edition is viewed, a copy leaves out what is dimmed and says so, and the Typst and LaTeX sources are of that edition. Tags have a list under the editions, with their letter and a new name everywhere at once (`RenameTag`). [Editions](architecture/editions.md) has the model on one page, and the manual has [one chapter](../manual/src/editions.md).
- Three small faults (30 December). A chart whose code takes more than a second is told of with a warning, not an error (`left_out` in `decker-typeset/src/rehearsal.rs`). **Ctrl+A** in Write selects all the text of a document that ends with a list decker writes, a figure or a formula: it selected one paragraph. Pandoc Markdown is read with brackets in attributes and addresses as decker's own is.
- `decker_kit` (31 December). The Python package is imported as `decker_kit`, since the module `decker` belongs to another package of PyPI. Scripts start with `import decker_kit as decker`. A macro that still imports `decker` is told so (`_macro.py`).
- Arabic everywhere the same (31 December). Noto Naskh Arabic comes with decker (`decker-typeset/fonts/noto-naskh-arabic`), and prints the Arabic of any document or slide. The exports to Typst and LaTeX take its files along; those to Word and PowerPoint name it for the runs with Arabic.
- Calibri and Arial without them (31 December). Carlito and Liberation Sans come with decker and print what names Calibri, Arial or Helvetica, in documents, slides and SVG pictures (`stand_in` and `with_as_wide` in `decker-typeset/src/fonts.rs`). The files keep the name they had. A Word file in one of them keeps it, where the import took no font at all (`font_of_the_text` in `from_docx/mod.rs`); Times New Roman and the others are still left to the layout.
- Editions, the ends that were left (31 December). `$val.exercisePoints$` is the total of the exercise it is written in (`decker-doc/src/points.rs`), and the panel says it. The command palette of Stage goes to a slide by its title or its number, pale when the edition seen leaves it out (`slidePlaces`). `--chapter` is fast for the last four editions built. The words are parted: **Answer key** for an exam and **Citation key** for an entry, **Tag** for editions and **Keyword** to find a notation (`keywords` in the file), **Paper with answer spaces** for what was the single booklet. **Only in** is now **Show in**, since any one of the tags is enough; the file still says `only`.
- A library of pictures, its first part (31 December): a folder with `pictures.toml`, in a third kind of window of decker Library, with small pictures, a search and keywords. **Send to library** is in the panel of a picture, in Write and Stage; **Picture from library…** opens the window, and **Insert** there copies the picture with its caption, credit and alt text ([how](architecture/pictures.md#the-library)). What tells the kinds of libraries apart in the interface is now one table (`ui/src/library/kinds.ts`).
- Extensions (31 December). A folder with an `extension.toml` adds macros and templates to decker (`decker-host/src/extensions/`). It comes with decker, in the Python package, or is the person's, or a document's; one that did not come with decker is asked about before its first macro. The Macros panel has a switch for each, and **Make my own copy** gives a person a macro to change, which knows when the extension has a newer one. A macro can ask (`decker.ask`, `macros/ask.rs`, `parts/macros/MacroQuestion.svelte`), and the command palette runs macros. The Exams extension is written with the public package only, which gained `ask`, `fields`, `show`, `create(template=…)`, `Document.questions`, `editions`, `value_files`, `insert_document` and `Block.show_in` for it; `set_metadata(editions=…)` had been losing what an edition does with the answer spaces, and a macro of an installed decker may not have found the program to open another document. [How extensions work](architecture/extensions.md).
- The library of pictures, its second part (31 December). The panel of a picture says when the library has another caption or credit for it, and **Use library version** takes them; nothing changes alone. The window marks the pictures that the document has. The three windows of decker Library share one list with its search and keywords (`parts/library/ManagedList.svelte`), so notations can be found by keyword too, and what a kind of library holds is one trait (`LibraryContent`, in `decker-session/src/manager/content.rs`). From a trial: the caption typed under a figure goes to the library when the picture has none of its own, a picture under CC BY comes with its credit printed (`Credit::must_be_shown`), the credit is on the right in Word too, and a trial shows one window for a library, as the program does.
- Extensions in French, and a yes that counts for the files (31 December). What the Exams macros ask and print is in `[words.fr]` of its `extension.toml`, found by `decker.ask`, `decker.Abort` and the new `decker.say` in the language of the window. The yes to an extension is kept with the fingerprint of its files, so a changed file asks again (`extensions/agreed.rs`). Of the editions: copied HTML has the number of `$val.exercisePoints$`, `decker info` numbers slides as the audience sees them, the Editions panel of Write says in a sentence what each edition prints, and the total of the exercise in the panel is that of the edition viewed.
- Which Python runs macros (31 December). A list like the interpreter picker of VS Code has the Pythons of the computer (`macros/pythons.rs` reads files and starts few of them), and the choice is for all documents or for one. The first macro asks, unless one was chosen or decker's own is there. decker's own is a file that decker gets, checks, updates and removes (`macros/component.rs`, `kit/installer/python.mjs`), and that an installer can carry. A `.venv` beside a document is no longer started before the person chose it or trusts the document's macros.
- Python at a click (31 December). decker's own Python is no longer made and carried by us: decker downloads the file python-build-standalone publishes, checks it and leaves out what no macro uses (`python-runtime.json`, `macros/component.rs`). When a computer has no Python, a line over the pages offers it before a macro fails, and a macro that is run asks one question (`PythonNotice.svelte`, `PythonQuestion.svelte`). CI downloads it for real on the three systems.
- Faults of a second trial from the manual (31 December). A formula Typst refuses in a solution or a tagged part costs only itself (`Counted::taken_back` in `decker-typeset/src/write/alone.rs`), and an answer key without anything else to leave out loses its answer spaces too. An answer space is selected by a click or an arrow. **Solution** chosen in a question starts a solution under it. The PDF exported from the window says what its edition leaves out. A page design to start from is a **Base layout**, and a **Template** is a document: the extension Everyday documents has three, a report, a meeting report and a letter.
- The Linux windows driven as a person does (31 December): file boxes, files dropped, the clipboard, a killed program, two screens, programs together (`apps/ui/smoke/person.mjs`). What it found is mended. A picture dropped on Write or Stage opened in the place of the document: WebKitGTK gives a page no dropped file any more, so Tauri takes the drop there and the page asks for the bytes (`crates/decker/src/dropped.rs`, `ui/src/backend/dropped.ts`), and no window goes to a file by itself. Words copied in a browser lost their styles when pasted, as the page could not read the clipboard. Swapping the two screens of a talk closed the slides and opened none: the window is moved now. A library window that was still opening kept to the first document that asked. A few words pasted from another program lost the spaces around them. On a screen of twice the dots, a Mac's included, a file dropped on Library went to another entry than the one under the mouse.
- A window whose page is dead can be closed (1 January). While there was unsaved work its close button waited for the page; now the page says that it hears, and after three seconds without that a box of the system offers to close (`decker/src/unanswered.rs`). The title stays, where WebKitGTK empties it. **Use library version** changes the caption printed under the picture too, when it was typed there (`PictureChange::printed`). The browser tests run one file for every two processors (`ui/e2e/run.mjs`).
- Five leftovers (1 January). In the list of Pythons **Enter path…** is the first line and nothing moves it while decker looks: a click on it could land on **Get decker's Python**, which had just taken its place. **Document and layout** in the View menu gives the keyboard to its panel when that is open already, where it closed it. A value the file does not have is named in the red box on the page and on the slide, in the person's language (`missing_value` and `in_a_box` in `decker-typeset/src/said.rs`). The line that says a PDF of slides is written also says how many were left out, drafts and others apart (`slides_left_out` in `decker-slides/src/printed.rs`).
- The title of a library window in the person's language (1 January). In a window of decker Library started for the first time, it stayed in English above a page in French when the file was read before the settings; it follows the language now, as in Write and Stage (`library/src/App.svelte`). The smoke test of Linux found it, one run in a dozen.
- The second audit of ergonomics (1 January): the four apps at 200 % on a small screen, ten tasks counted, and the same names and keys everywhere; see [the audit](audits/2027-01-ergonomics.md). **Reuse slides…** no longer squeezes its rows when there are many slides, Enter works from a list of a box (`ui/src/parts/dialog.ts`), long exports and imports say that they run (`ui/src/parts/Busy.svelte`), and what the start screen opens is under its button.
- The proposals of that audit, built (1 January). **All editions** in the PDF box writes a file for each edition under one name, and asks before it replaces one (`FileWork.exportEach`, `ui/src/parts/ReplaceBox.svelte`); `decker typeset --all-editions` does the same. The filters of decker Library open from a button in a narrow window, Stage starts without **Properties** under 800 pixels and has a **Review** menu, and "picture" finds **Figure…** first.
- Third audit of the looks (31 December, `docs/dev/audits/2026-12-looks-3.md`): the apps with their French words (`looks/walk.mjs --views french`) and the pages of every base layout, template, presentation and exam. In `decker.typ`: `balanced` cuts a centered title in lines of about the same length, `running` shares a header between two titles, lists and code keep away from the text in tight layouts. Base layouts already published are as they were: only the shared template changed.
- After the looks (1 January), what needed no decision. The notes of a slide keep their empty lines (`markdown::read_paragraphs`), and print in the font of the slide. A French sentence says "l’équation (1)" and "la section 2" (`decker-doc/src/in_sentence.rs`): the rule is `[said_references]` in the words of a language, the text is not changed, and the pages, Word and LaTeX ask the same place; pandoc has the small letter only. What is between the number of a caption and its words is a word too (`caption_separator`). A sentence that ends with a colon stays with the list or the equation after it (`introduces` in `write/keep.rs`). The base layout **Letter** (`layouts/letter.toml`, `decker-doc/src/letter.rs`) prints the title as the subject, under paragraphs in the styles `sender`, `recipient` and `place-date`. The columns of a last page are not balanced: Typst has no such thing, and putting the text in a box to do it would take floats, footnotes and line numbers away from it. The language of the person and that of the document are kept apart (`kit/crates/decker/tests/languages.rs`: every format is the same file for both persons): a new section of slides, a new entry of the index and a theorem copied as HTML took their words from the wrong one, and the red boxes now follow the window at once (`Call::Speak`, `decker_words::follow`).
- Captions and references as the person wants them (1 January). The layout has options for captions (`[layout.captions]`) and for cross-references (`[layout.references]`), once for the document and again for each kind that has a number (`decker-layout/src/captions.rs`), with examples in the panel. One reference can have a form of its own, or name several things. The rule `[said_references]` and `caption_separator` are gone: the words of all six languages have `[captions]` and `[sentence]`. LaTeX gets the words written out and no longer `\autoref`. New documents can start in another language than the interface, and the files of editions are named in the language of the document. See [the page on it](architecture/captions-and-references.md).
- Faults of the third trial, captions, numbers and exports (1 January). A chapter typeset apart is now told the words of the titles that it prints in a reference (`titles_of` in `decker-typeset/src/parts/cut.rs`): they came out blank, and in the PDF too. The letters of such a title are no longer taken for the place of the section (`decker-copy` in `decker.typ`), which gave **Chapter only** the pages of the chapter before. LaTeX and Word get the quotation marks of the PDF, chosen by Typst's own rules (`decker-typeset/src/quotes.rs`), and no straight one is left for `babel` to read as a command in German or Dutch. Listings and theorems are numbered by chapter when figures are. A listing has its caption in the panel, and the arrows stop on it. A word of one's own can have a plural. The check of translations skipped the sentences of any file that names its tests at the top (`words/rust.mjs`), so those of a PowerPoint import were only in English.
- Fixes from the third trial, second half (1 January). In a PDF that Talk presents, the pictures are smoothed as those of a presentation are (`decker-typeset/src/pdf_pages.rs`). The web view of Linux still dropped thin lines of a picture shown at less than half its size: see the next entry. File boxes open beside the document, or in the last folder used, and have a title in the language of the interface (`ui/src/backend/boxes.ts`). A PDF dropped on an entry of the library is attached to it. **@** also finds the notations of the document, and the acronyms and notations of the notation library (`decker-session/src/complete.rs`). The agreement for an extension lists every file it covers, and an extension that adds nothing says why. `decker doctor` is in the language of the person; a report of a problem stays in English.
- What the third trial left (1 January). Thumbnails and the next slide get pictures of their own size, so the thin lines of a plot stay (`decker-typeset/src/small.rs`, "Each view has pictures of its own size" in `architecture/stage.md`); a talk from a PDF asks the pages beside the one shown ahead. PowerPoint gets the quotation marks of the PDF, and an import turns those the language prints back into the straight ones that were typed (`with_typed_quotes`), a file made in PowerPoint too. The name of a theorem has the same marks as the text in the PDF, LaTeX and Word. The dictionaries of `decker doctor` are said in the language of the person. The smoke tests wait until `xclip` has the clipboard.
- After the third trial was checked again (2 January). An apostrophe before a year or inside a word is written as one before Typst sees it (`apostrophes` in `decker-text/src/language.rs`): Typst's own guess looks only at the character before, and "'90 e l'arte" became a quotation, in the exports too. **Save** during a macro waits for its end (`followMacro` in `ui/src/session/openFile.svelte.ts`), and a macro that fails leaves a saved document saved (`SavedText` in `decker-session/src/saving.rs`). **@** finds a notation by its symbol and the words of its description, and lists those of the document at once. The command search has every setting of **Document and layout**, made from what the panel draws (`ui/src/document/settings.ts`); `settings_search.test.mjs` reads every label of the panel and looks for it. The pages kept in `chapters/.places` name the decker that counted them, and another one counts them again (`last_build.rs`).
- What those fixes left (2 January). Every view of a slide gets pictures made for the size it draws at, not only the thumbnails: the canvas of Stage at each zoom and at a click, both windows of Talk, the preview, the choice of slides and of layouts, the comparison of versions (`SlidesFitted` and the `width` of other calls, `ui/src/slides/fittedPages.svelte.ts`). The pages of Write still get their pictures whole. The pictures of the manual keep the color of small things: their palette is chosen by coverage (`apps/manual/shots.mjs`). Seen in the real windows at the same time: a hole under the titles of some groups of fields in Stage (a fieldset in a flex column, see `controls.css`), a white line beside a dark slide in Talk, slides that moved when a badge came in the presenter's bar, and a white menu of editions in the dark window.
- What those left in turn (2 January). The pages of Write get pictures made for the zoom and the screen too: the window says its scale with the pages it shows (`Call::Look`), and the session sends them so ("Pictures on the pages" in `architecture/typing.md`). In a document of 60 large pictures, scrolling takes as long as before the first time and a fifth less after. A picture replaced on the disk shows at once in Write and in Stage, in a drawing of a document too (`decker-typeset/src/files_read.rs`). In Stage: a slide number, a date or a footer that the layout, its theme or the slide prints already is refused, with where it is; a new shape or line has a tone of the accent that is seen on a dark slide (`Look::accent_shown`); a new plot is as large as its box; the list of languages ticks the one in use, in Write too.
- The audience and the laser (2 January). While the laser moved, the audience's window asked its picture again at each move and dropped the answer to the move before: a speaker who went on to the next slide still pointing left the audience on the slide before until the laser rested, when the picture took longer than the time between two moves. A screen now asks when the slide, the click or the size changes, and an answer older than the one shown no longer replaces it (`ui/src/parts/slides/Screen.svelte`). The browser tests can hold back what the host answers each window (`heldWindows` in `talk/e2e/harness.mjs`).
- The fourth trial, first part (2 January): five first uses of Stage and Talk in the windows of Linux. Shift+Tab has a name of its own there, which WebKitGTK does not know: it was no key at all for decker, in any of its programs (`ui/src/commands/keyNames.ts`). In a talk on two screens the keys went to the window of the audience, which had none: both windows take them now, and the audience's closes with the presenter's ("The keys work in both windows" in `architecture/talk.md`). Lines pasted in a text of a slide became one paragraph: they stay paragraphs, and a list of a web page or of Word stays a list (`decker-slides/src/edit/pasted.rs`). The note of a PDF being written is kept when another page is shown (`PdfDeck.draft`).
