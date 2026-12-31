# Parity of the Kit with the old decker

The old code was removed from the branch `rebuild` on 23 December 2026 (it is on `main`
and in the history); the paths of old files below are those it had.

What a person or a script can do with the old code (root `crates/`, `apps/`, `python/`,
`docs/src/`), and whether the Kit (`kit/`) can do it too. Written on 9 December 2026, at
commit `2871387`, after stages 7 and 8; the rows of gaps 4, 5, 6, 7, 9 and most of 18 and 20 were
closed afterwards (marked in the table of gaps). It is meant to drive the work before the switch
(stage 9 of `docs/design/design.md`) and the decision to make it.

How it was made: the old manual (`docs/src/*.md`, which documents every command and key of
the old apps, generated in part from their source), the old command line
(`crates/deck-convert/src/main.rs`), the window commands of the old app
(`apps/deck-app/src-tauri/src/lib.rs`, 163 of them) and the Python package were read; each
capability was looked for in the Kit's code (command registries `kit/apps/*/src/commands.ts`,
the words table `kit/apps/ui/src/words/en.ts`, inspectors `kit/apps/ui/src/*/fields.ts`,
the host's calls `kit/crates/decker-host/src/messages.rs`, the libraries). Some facts were
checked by running the Kit's `decker` command on the old examples and fixtures (see
"Old files").

Words used in the tables:

- **has**: the Kit does it; the place is given.
- **partly**: the Kit does some of it; what is missing is said. Often the library can do
  it and the window has no button for it, or it can only be done by typing in the source
  pane.
- **missing**: nothing in the Kit does it.
- **dropped**: `docs/design/design.md` or `docs/dev/history.md` says it is not carried
  over; the line is cited.

> The counts and the list below were made on 9 December. Much was closed since: a line marked "closed" is done, and
> the tables further down say how. For what is missing today, look for **missing** and **partly** in the tables.

## Summary

Of **247** capabilities of the old code listed below: **190 has**, **34 partly**,
**21 missing**, **2 dropped** on purpose (13 more rows list what only the Kit has, marked
"new", and are not counted).

The Kit is ahead of the old code in several places the old one never had: versions and
sharing with git, merging a co-author's Word file back as tracked changes, editing as
source beside the pages, Typst projects, slide transitions and hidden slides, PowerPoint
transitions both ways, one window per document, typed diagnostics. The libraries are
mostly complete; **most gaps are in the windows**: the library can do it, no button or
panel offers it.

The gaps that matter most to a user, most important first. Sizes are rough: small is a
day or two, medium about a week, large more.

| # | Gap | Size | Where it would go |
|---|---|---|---|
| 1 | **Old files do not open, and there is no way to bring them over.** A `paper.md` is refused (header fields `math_preamble`, `[bibliography]`, `[notations]` are unknown), a `.deck` folder (`deck.json`), a `.deckz` and a `.fig.json` drawing are not read. The design accepts this (design.md, line 11), but the owner's own documents and `examples/` are in the old format. A `decker migrate` (paper.md → document.md, deck.json → presentation.toml, .fig.json → .drawing) or at least a documented route through the old program's exports is needed before the old code is deleted. | medium | `decker-convert` (`from_old/`), `decker-cli` |
| 2 | (closed for documents; see the tables) **No spell checking.** The old Write underlined misspelt words (English and French bundled, Hunspell dictionaries of the computer, add to dictionary, ignore all). Promised by design.md, line 250. | medium | `decker-session` (per block, cached), `apps/ui` |
| 3 | (bibliography closed: see the tables) **No notation manager** (notations, acronyms, styles, groups, languages), no import of a LaTeX preamble into notations, no export of the notations. The library edits them (`decker-science/src/notations/edit.rs`). The bibliography manager is done (`apps/ui/src/parts/bibliography/`; fetching an entry by DOI or arXiv is left out). | large | `apps/ui` (a panel), `decker-host` calls; LaTeX → notations reader in `decker-science` |
| 4 | (closed: see the tables) **Character formatting in Write is short:** no superscript, subscript, small capitals, highlight, color, link (Ctrl+K, open a link), character style of one's own. The library has them all (`decker-text` `StyleChange`). | small | `apps/write/src/commands.ts`, `apps/ui` |
| 5 | (closed: see the tables) **Insert menu of Write is short:** no page break (Ctrl+Enter), table of contents, list of figures/tables, index entry and index, list of symbols, list of acronyms, block of raw Typst; no heading shortcuts (Ctrl+Alt+1/2/3/0). The blocks exist (`BlockKind::PageBreak`, `Listing`, `Raw`, inline `IndexMark`). | small | `apps/write`, `decker-session` input |
| 6 | (closed: `definitions.typ`, `typst_template`) **Typst definitions of one's own are gone from documents:** no `math_preamble`, so no `#let` for formulas, no paragraph or character styles defined in Typst (they print plain), and a Typst template of one's own (`typst_template`) is stored in the layout but never used by the typesetter. | medium | `decker-doc` (metadata), `decker-typeset/src/write` |
| 7 | (closed: bundled packages, `fonts/`) **No bundled Typst packages and no `fonts/` folder.** CeTZ and cetz-plot are not served (`decker-typeset/src/engine.rs`, line 289), so old figures, plots and the Python plot helpers do not typeset; fonts in a document's or presentation's `fonts/` are never loaded (`Engine::with_fonts` is never called with them). | small | `decker-typeset` (engine, files) |
| 8 | (closed but for dragging in the timeline: see the tables) **Builds can hardly be edited in Stage:** only "appear at the next click" and remove. No disappear, no move/size/turn/color step by dragging at a click, no timeline, no on click / with / after previous, no delay or easing, no "view the slide at click n" on the canvas. The model has all of it (`decker-slides/src/animation.rs`, commands `MoveStep`, `ChangeStep`). | medium | `apps/ui/src/parts/slides/Builds.svelte`, canvas |
| 9 | (closed: see the tables) **Figure, table and heading panels of Write lack fields:** panels of a figure, crop, landscape page, across the columns, merged cells, column widths, unnumbered heading, appendices, number a list from. All in the model; only typed in the source. | small | `apps/ui/src/parts/Inspector.svelte` |
| 10 | (partly closed: video, Typst figure, plan slide, distribute, mirror; see the tables) **Stage lacks tools of the old editor:** insert a video, a Typst figure, a plan slide; (closed) freehand and Bézier paths and point editing; distribute; mirror of shapes; the element's right-click menu; table cell merge, fill and column widths; crop and mask of pictures; a video's playback panel; subsections; section headers in the sorter. | medium | `apps/stage`, `apps/ui/src/parts/slides` |
| 11 | (closed: see the tables) **Talk lacks the pen, the white screen, and presenting from Stage with the presenter view;** no presenting of any PDF (old `decker-viewer`, with `talk.notes.md`). | medium | `apps/talk`, `apps/stage` |
| 12 | **Preview with LaTeX and `--compile` are gone**: no way to see the LaTeX export typeset, with LaTeX's errors listed. | medium | `decker-convert/src/latex`, `apps/write` |
| 13 | (closed: rewritten as `kit/python` and the Macros menus) **The Python package and the macros are gone** (`decker-slides` on PyPI: build decks from data, `add_plot`, `add_bars`, `add_table`; scripts run from the editor as one undo step). Not mentioned by the design. Decide: rewrite for `presentation.toml`, or drop it on purpose. | large (or a decision) | `python/` against `decker_slides::format` |
| 14 | **Presentation outputs and tools of the command line**: (closed but for `paper-layout`, whose records are written in the app: notes, pictures, Typst project, `info`, `copy`, `pack`, `unpack`, `notations`) | medium | `decker-cli`, `decker-convert` |
| 15 | **Layouts from and to files**: reading a layout from a LaTeX preamble, a Typst template or a Word template (`.dotx`) into a document, and writing one as a LaTeX preamble, a Typst template or a `.dotx` ("From a file…" in the old Layout tab). The importers read a page from a whole document only. | medium | `decker-convert`, `decker-cli`, `apps/write` |
| 16 | (closed) **Reusing slides and layouts**: insert slides from another presentation (with their pictures, layouts, themes), save a layout to a file and load it, send a presentation as one file (`.deckz`). | medium | `decker-slides`, `decker-host`, `apps/stage` |
| 17 | (closed for Word: charts and SmartArt are drawings, `from_pptx/charts/`, `from_pptx/smartart.rs`) **LaTeX import** turns the `\newcommand`s of formulas into notations again (`from_latex/notations.rs`); `\index`, tracked changes, acronyms and `\hl` are read too. Closed. | medium | `decker-convert/src/from_docx`, `from_latex` |
| 18 | (nearly closed: see the tables) **Layout panel of Write is short**: margins, running heads, line and paragraph spacing, indent, heading fonts and sizes, numbering patterns, list and footnote numbering, names of figures and tables, ruled tables, roman tables, equation numbers on the left, roman front matter, PDF standard, LaTeX class, authors' affiliations. All in `decker-layout`; only typed in the header of the source. | small | `apps/ui/src/document/fields.ts` (one line each) |
| 19 | **Clipboard with other programs**: rich text out (Word, mail) and in (titles, lists, tables, styles from Word or a browser), pictures pasted into a document. | medium | `apps/ui/src/document`, `decker-convert` (HTML) |
| 20 | (partly closed: see the tables) **Smaller conveniences of Write**: word count by part (text, abstract, notes, captions), reorganizing sections from the outline (drag, ↑ ↓ ← →), Save as, the help page (F1), export a PDF with the changes accepted. | small each | `apps/write`, `decker-session` |

## Tables by area

Old locations: the manual pages are in `docs/src/`, the old app in `apps/deck-app/`
(`src/lib/Editor.svelte` for slides, `src/lib/PaperEditor.svelte` for documents,
`src-tauri/src/lib.rs` and `paper.rs` for their commands), the libraries in `crates/`.
Kit paths are under `kit/`.

### Write: files and window

| Capability | Old | Kit |
|---|---|---|
| New document, open, recent documents | `docs/src/papers.md` "The editor"; `paper_new`, `paper_open` | **has**: `apps/write/src/commands.ts` (`newDocument`, `open`), start screen `start.recent` |
| Save (Ctrl+S) | `paper_save` | **has**: `save` |
| Save as (Ctrl+Shift+S), a new document kept in a working folder until saved | `papers.md`, line 294 | **has**: `saveAs` and `saveAsFolder` (`Call::SaveAs`, `decker-host/src/files.rs`): a document is one `.dkw` file, a presentation a `.dks` file, or a folder; the copy keeps the versions; a new document is made as a file at once |
| Close the document, back to presentations | `paper_close` | **dropped** in that form: Write and Stage are separate apps (design.md, lines 7–9) |
| Unsaved-changes guard | `docs/src/editor.md` | **has**: `LeaveBox.svelte`, before Close, Open, New, an import and the closing of the window |
| Recovery of unsaved work every 20 s, offered at the next opening | `papers.md`, line 244; `apps/deck-app/src-tauri/src/recovery.rs` | **has**: `decker-session/src/folder.rs`, `recovery.question` |
| Files changed by another program | not in the old app | **has** (new): `outside.reload` |
| Undo, redo (a word is one step) | `paper_undo` | **has**: `undo`, `redo`; `decker-session/src/history.rs` |
| Zoom | old status bar | **has**: `zoomIn`, `zoomOut`, `zoomReset` |
| Outline of sections, click to go | `papers.md`, line 237 | **has**: `apps/ui/src/parts/Outline.svelte` |
| Reorganize sections from the outline (drag, ↑ ↓ ← →, Alt+Shift+arrows) | `papers.md`, lines 238–242 | **missing**: `Outline.svelte` only goes to a section; `MoveBlock` moves one block |
| Problems listed (blocks Typst refuses) | `papers.md`, line 130 | **has**: `Remarks.svelte`, `decker-session/src/check.rs` (more checks than before) |
| Command palette | not in the old app | **has** (new): `palette` |
| Help page, F1 | `apps/deck-app/src/lib/Help.svelte`, `docs/src/keys.md` | **has**: `help`, `apps/ui/src/parts/Help.svelte`, read from the registry |
| Settings: your name | `paper_set_author` | **has**: `settings`, `Call::SetAuthor` |
| Settings: dictionaries, underline misspelt words | `papers.md`, lines 281–292 | **partly**: underlining is switched on or off in the status bar and the Format menu (`toggleSpelling`), the choice is kept per person; the folder for dictionaries is said when one is missing; no Settings page listing the dictionaries found, no "Add dictionary…" button |
| Remember panels and their sizes | `editor.md`, line 82 | **partly**: panels toggle; not checked that they are remembered |

### Write: typing and character formatting

| Capability | Old | Kit |
|---|---|---|
| Caret, selection by keys and mouse (word, triple click) | `papers.md`, lines 21–26 | **has**: `decker-session/src/open/input` |
| Enter, Backspace rules (join, leave a list) | `papers.md`, lines 25–26 | **has**: `open/input` |
| Tab / Shift+Tab in lists and tables | `papers.md`, line 27 | **has** |
| Bold, italic, underline (Ctrl+B, I, U) | `papers.md`, line 28 | **has**: `toggle("bold")`… |
| Strikethrough (Ctrl+Shift+X) | `papers.md`, line 30 | **has**: `strike` |
| Superscript, subscript (Ctrl+Shift+=, Ctrl+=) | `papers.md`, line 29 | **has**: `superscript`, `subscript` (`apps/write/src/formatCommands.ts`) |
| Small capitals (Ctrl+Shift+K) | `papers.md`, line 30 | **has**: `smallCaps` |
| Highlight (Ctrl+Shift+H) | `papers.md`, line 31 | **has**: `highlight` |
| Color, size, font of words | `papers.md`, line 660 | **partly**: color has (`textColor`, `apps/ui/src/parts/FormatBar.svelte`); size and font are not in the model (`decker-text/src/style.rs`) |
| Code (monospace) | not in the old app | **has** (new): `code`, Mod+E |
| Clear formatting | not in the old app | **has** (new): `clearStyle` |
| Links: Ctrl+K, edit, remove, open; Ctrl+click opens | `papers.md`, lines 250–253; `paper_open_link` | **has**: `link` (Mod+K: add, change from inside it), `openLink`, `removeLink`; the Rust call `OpenAddress` (`decker-host/src/address.rs`) opens web and mail addresses only |
| Bare addresses become links | `papers.md`, line 700 | **partly**: links are written `[text](address)` (`decker-text/src/markdown/mod.rs`); a bare address is not made a link there |
| Character styles of one's own (Typst functions) | `papers.md`, lines 175–186 | **has**: `charStyle`, `clearCharStyle` apply and clear a name; a function of that name in `definitions.typ` prints it (`decker-typeset/template/decker.typ`, `styled-text`) |
| Inline formula `$…$`, shown as source while the caret is in it | `papers.md`, lines 41–46 | **has**: `insertFormula` (Mod+M), the formula panel |
| Footnote `^[…]` | `papers.md`, line 690 | **has**: `insertNote` (Mod+Alt+F) |
| Completion after `@` (labels, entries, acronyms) | `papers.md`, line 43 | **has**: `apps/ui/src/document/completion.ts`; also notations in a formula (new) |
| Citation with locator `@key[p. 12]`, reference forms `[]`, `[Fig.]`, `[page]` | `papers.md`, lines 675–683 | **has**: citation and reference panels (`citation.locator`, `reference.form`) |
| Acronyms, first use long | `notations.md` | **has**: inline `Acronym` (`decker-text/src/inline.rs`) |
| Index entry (Alt+Shift+X), `[term]{index}` | `papers.md`, lines 226–234 | **has**: `insertIndexEntry` (Mod+Alt+X), `apps/ui/src/parts/inspect/IndexPanel.svelte` |
| Copy, cut, paste within decker (with styles, blocks, renamed labels) | `papers.md`, lines 93–98 | **has**: copy as source, `History::join_since` (`history.md`) |
| Paste as plain text (Ctrl+Shift+V) | `papers.md`, line 34 | **has**: Mod+Shift+V pastes plain text; "Paste as Markdown" is in the Edit menu |
| Rich copy to other programs (HTML) and rich paste from Word or a browser | `papers.md`, lines 100–107; `apps/deck-app/src/lib/pasteHtml.ts`, `copy_html` | **has**: `decker-convert/src/html`, `Call::CopyRich`, `Call::PasteHtml`; formulas go out as LaTeX; a picture on the clipboard becomes a figure |
| Spreadsheet cells pasted over table cells | `papers.md`, lines 71–73 | **has**: tab-separated text or an HTML table over the cells from the caret's, the table grows (`decker-session/src/open/input/paste.rs`) |
| Find, replace, replace all, capitals (Ctrl+F, Ctrl+H) | `papers.md`, lines 117–123 | **has**: `FindBar.svelte`, whole words too, in documents and presentations; no Ctrl+H |
| Word count in the status bar | `papers.md`, line 109 | **has**: `status.words` |
| Word count by part (Ctrl+Shift+G) | `papers.md`, lines 109–115; `crates/deck-core/src/paper/count.rs` | **partly**: the status bar also shows the words of the selection and of the section of the caret (`Shown::selected`, `Shown::section`); no count by part (abstract, notes, captions) |
| Spell checking | `papers.md`, lines 281–292; `crates/deck-spell` | **has**: `decker-spell`, `decker-session/src/spelling.rs`; red wavy lines under misspelt words, right click or the menu key for suggestions, ignore once, ignore in the document (`spelling.txt`), add to the dictionary; language of words and paragraphs; a text in another language is not flagged. text boxes, cells, captions and notes of presentations in Stage, F7 and Shift+F7 in Stage and in Write (Write opens the word's menu). Left out: layouts and themes |

### Write: blocks

| Capability | Old | Kit |
|---|---|---|
| Paragraph, headings 1–3, lists, quotation (block menu) | `papers.md`, line 125 | **has**: paragraph shapes `shape.*` |
| Heading shortcuts Ctrl+Alt+1/2/3/0 | `papers.md`, line 32 | **has**: `heading1`… `paragraph`, `apps/write/src/insertCommands.ts` |
| Heading without number, label | `papers.md`, line 640 | **has**: `apps/ui/src/parts/inspect/HeadingPanel.svelte` |
| Appendices start here | `papers.md`, lines 48–51 | **has**: `HeadingPanel.svelte` |
| Paragraph alignment (`{align=center}`) | `papers.md`, line 641 | **missing**: `Paragraph` has only text (`decker-doc/src/block.rs`) |
| Numbered list starting at any number ("Number from") | `papers.md`, lines 684–689 | **has**: `apps/ui/src/parts/inspect/ItemPanel.svelte` |
| Equation (Typst math), label, numbered | `papers.md`, line 126 | **has**: `insertEquation`, `equation.numbered` |
| Figure: picture copied into the folder, width, label, alt text | `papers.md`, lines 707–787 | **has**: `insertFigure`, `figure.width`, `figure.alt` |
| Figure of panels (a), (b) | `papers.md`, lines 738–746 | **has**: `apps/ui/src/parts/inspect/FigurePanel.svelte` (add, remove, label a panel) |
| Crop of a picture | `papers.md`, lines 782–787 | **has**: `FigurePanel.svelte`, in points |
| Landscape page, across the columns | `papers.md`, lines 748–764 | **has**: `apps/ui/src/parts/inspect/Placement.svelte`, for figures and tables |
| Long tables over pages, header repeated | `papers.md`, lines 766–773 | **partly**: the PDF repeats the header rows (`decker-typeset/template/decker.typ`, line 197); the LaTeX export writes no `longtable` |
| Table: insert, Tab between cells, rows and columns | `papers.md`, lines 67–76 | **has**: `insertTable`, `rowAbove`… |
| Table: column alignment, header rows | `papers.md`, lines 77–79 | **has**: `table.align`, `table.headerRows` |
| Table: column widths | `papers.md`, lines 80–82 | **has**: `TablePanel.svelte` (`table.width`) |
| Table: merge and split cells | `papers.md`, lines 83–89 | **has**: `TablePanel.svelte` |
| Caption typed on the page (figures, tables) | `papers.md`, lines 62–65 | **has**: `Part::Caption` |
| Theorem, lemma, … proof; name; label | `papers.md`, lines 133–145 | **has**: `shape.theorem`…, `theorem.name` |
| Paragraph styles of one's own (note, epigraph) | `papers.md`, lines 154–173 | **partly**: `BlockKind::Styled` kept and exported; its look is not defined anywhere (no Typst definitions); no menu entry |
| Code listing with language and caption | `papers.md`, lines 188–197 | **has**: `insertCode`, `code.language` |
| Raw Typst block, with its LaTeX twin | `papers.md`, line 651 | **has**: `insertRaw`, `RawPanel.svelte` |
| Page break (Ctrl+Enter) | `papers.md`, lines 221–225 | **has**: `insertPageBreak` |
| Table of contents, list of figures, list of tables | `papers.md`, lines 215–221 | **has**: `insertContents`, `insertFigureList`, `insertTableList` |
| List of picture credits | (new) | **has**: `insertCreditList`, `insertCredits`, `newCreditsSlide` |
| Index (`#decker-index()`) | `papers.md`, lines 226–234 | **has**: `insertIndex` |
| List of symbols, list of acronyms | `papers.md`, lines 210–215 | **has**: `insertSymbolList`, `insertAcronymList` |
| Drawing made with the tools of the slides | `papers.md`, lines 712–721 | **has**: `insertDrawing`, `editDrawing`, `apps/write/src/Drawing.svelte` (new format: a `.drawing` folder) |
| Typst figure (`figures/plot.typ`, CeTZ) | `papers.md`, line 709 | **partly**: `.typ` pictures not handled (`history.md`); a drawing can hold a Typst element, but CeTZ is not bundled |
| Comments: add, answer, edit, resolve, delete | `papers.md`, lines 255–262 | **has**: `addComment`, `apps/ui/src/parts/Review.svelte` (better anchored than before) |
| Tracked changes: on/off, next/previous, accept, reject, all | `papers.md`, lines 264–279 | **has**: `trackChanges`, `acceptAll`, `rejectAll`, panel; changes of whole blocks too |
| Export a PDF with the changes accepted | `papers.md`, line 271 | **partly**: `decker-typeset` can print `Final`; no command offers it |

### Write: the document panel and the layout

| Capability | Old | Kit |
|---|---|---|
| Title, authors, abstract, keywords, date, language | `papers.md`, line 199 | **has**: `apps/ui/src/parts/DocumentPanel.svelte` |
| Authors' affiliations, email, corresponding | `papers.md`, line 628 | **partly**: name and email in the panel; affiliations, ORCID, corresponding in the source (`history.md`) |
| Bibliography: new, import a `.bib`, edit, paste BibTeX, cite | `papers.md`, lines 199–205; `docs/src/citations.md`; `apps/deck-app/src/lib/Bibliography.svelte` | **has**: the Bibliography panel (View menu, `toggleBibliography`, Insert > New entry): list with search and sort, form by entry type, delete, duplicate, rename a key (citations follow), paste BibTeX, import a `.bib` or CSL-JSON file, Cite at the caret, uses that go to their place, marks for uncited entries and missing fields; the file is edited without rewriting what was not touched (`decker-science/src/bib/source.rs`); keywords as chips with suggestions, a Keywords view (rename, merge, delete, near-duplicates), a master library (per-person setting) to cite and copy from, and "keep only cited entries". Left out: fetching an entry by DOI or arXiv |
| Citation style, CSL file of the folder | `papers.md`, lines 201–203 | **has**: `layout.citations`; `decker-science/src/csl.rs`. Adding a `.csl` is by hand |
| Notations: new, import a `.toml`, insert, language, tags | `papers.md`, lines 205–210 | **has**: the Notations panel adds, edits (with tags and group) and inserts entries, edits the languages of the file, writes a symbol per language, and takes entries from a master `notations.toml` |
| Notation manager (notations, acronyms, styles, groups, languages; rename follows) | `docs/src/notations.md`; `apps/deck-app/src/lib/NotationManager.svelte` | **has**: the Notations panel (View menu, `toggleNotations`, Insert > New notation): list with search and groups, add and edit notations, acronyms and abbreviations, delete, duplicate, move up or down, new group, rename (formulas and acronyms follow, one undo), insert at the caret, click a use to go to it, mark unused entries, acronyms used and not defined; `notations.toml` is edited section by section and keeps its comments and order (`decker-science/src/notations/source.rs`). A master notations library (setting `notations_library`) lists entries with search and groups, adds them with what they need, updates and sends them, adds the missing ones and keeps only the used; symbols, units and descriptions are written per language with the file's default as fallback. Left out: a typeset preview of the symbol, editing styles, decker Stage |
| Layout base (built-in layouts, journals) | `papers.md`, lines 797–809 | **has**: `layout.base`, 17 bases in `decker-layout/layouts`, 14 journals in `decker-layout/journals` |
| Paper, columns, two-sided, title page, page numbers, watermark, font, size, justify, hyphenate, line numbers, headings numbered, chapters, by-section numbering, table captions above, endnotes | `papers.md`, lines 917–947 | **has**: `apps/ui/src/document/fields.ts` |
| Margins, gutter, leading, spacing, indent, heading font/sizes/space, numbering patterns, list numbering, footnote numbering, running heads, figure/table names, ruled tables, roman tables, equation numbers left, roman front matter, PDF standard, LaTeX class | `papers.md`, lines 917–947 | **partly**: all of them have a field in the panel of the document (`apps/ui/src/document/fields.ts`) except paragraph spacing, the LaTeX class and authors' affiliations, which stay in the header of the source |
| Typst definitions (`math_preamble`) | `papers.md`, line 627 | **has**: a file `definitions.typ` beside `document.md` (or `presentation.toml`), read when present, imported by the source: its `#let`s serve formulas and Typst blocks, its functions style paragraphs and characters; a mistake is a diagnostic at its line (`decker-typeset/src/write/mod.rs`, `typeset.rs`; `decker-session/src/companions.rs`). An old header key `math_preamble` is still refused (gap 1) |
| Typst template of one's own typesetting the document | `papers.md`, lines 865–893 | **has**: the layout's `typst_template` names a file of the folder, applied as `#show: template.with(title:, authors:, affiliations:, abstract:, keywords:, date:)` (`Options::template`); one that does not compile is left out with a diagnostic |
| Layout "From a file…" (LaTeX, Typst, Word template) | `papers.md`, lines 834–836; `paper_layout_from` | **missing** |
| A layout records its base's version | not in the old code | **has** (new): `Layout::base_version` |

### Write: exports

| Capability | Old | Kit |
|---|---|---|
| PDF; PDF/A, PDF/UA; metadata | `papers.md`, lines 302–307 | **has**: `exportPdf`; `decker-typeset/src/output.rs` (`pdf_standard`) |
| LaTeX project, journal classes, notations as commands | `papers.md`, lines 1032–1102 | **has**: `exportLatex`; `decker-convert/src/latex`; journals as records |
| LaTeX `--compile`; Preview with LaTeX (F5 refresh, errors listed) | `papers.md`, lines 1034–1067; `paper_latex_preview`, `crates/deck-convert/src/latex_run.rs` | **missing** (a test compiles the export when LaTeX is installed) |
| LaTeX: the `latex/` folder copied beside `main.tex` (a journal's `.cls`, `.bst`) | `papers.md`, lines 1043–1045 | **has**: `latex::class_files` copies its files beside `main.tex` |
| Typst project | `papers.md`, line 310 | **has**: `exportTypst`; `decker-convert/src/typst_project.rs` |
| Word file (styles, fields, equations, comments, tracked changes, Zotero fields) | `papers.md`, lines 990–1030 | **has**: `exportWord`; `decker-convert/src/docx`. CSL styles, SVG and PDF pictures are placeholders (`history.md`) |
| Word template (`.dotx`) of a layout | `papers.md`, lines 831, 849 | **missing** |
| pandoc Markdown folder | `papers.md`, lines 953–988 | **has**: `exportPandoc`; `decker-convert/src/pandoc` |
| A copy of the Markdown file | `papers.md`, line 314 | **has** in effect: `document.md` is the file |
| Drawings exported (PDF for LaTeX, PNG for Word, SVG for Typst) | `papers.md`, lines 794–795 | **has**: `decker-convert/src/drawings.rs` |

### Write: imports

| Capability | Old | Kit |
|---|---|---|
| Import LaTeX (text, formulas, figures, tables, title block, page, bibliography, `.bbl`) | `papers.md`, lines 321–422 | **has**: `decker-convert/src/from_latex`, `importFile`; arXiv set 52 of 52 |
| LaTeX: `\newcommand`s of formulas become notations | `papers.md`, lines 361–367 | **partly**: macros are expanded (`from_latex/mod.rs`, line 3); the formulas no longer use notations |
| LaTeX: acronyms (`\newacronym`, `\DeclareAcronym`, `\gls`, `\ac`) | `papers.md`, line 366 | **has**: definitions go to `notations.toml`, uses become acronyms (`from_latex/marked.rs`; glossaries, acro, acronym) |
| LaTeX: `\index`, `\printindex` | `papers.md`, line 390 | **has**: `from_latex/marked.rs` |
| LaTeX: tracked changes of the `changes` package | `papers.md`, lines 388–389 | **has**: `\added`, `\deleted`, `\replaced` become tracked changes signed with their `id` |
| LaTeX: TikZ and unknown environments kept as raw LaTeX | `papers.md`, lines 414–419 | **has**, otherwise: algorithms kept as code; the source of a TikZ figure kept in a file, typeset at the LaTeX export |
| LaTeX: a journal's `.cls`, `.bst`, `.sty` copied into the document | `papers.md`, lines 410–412 | **partly**: the class and the BibTeX style go to `latex/`; `.sty` files are not copied |
| Import Word (text, lists, notes, equations, pictures, tables, comments, tracked changes, title block, layout) | `papers.md`, lines 424–488 | **has**: `decker-convert/src/from_docx` |
| Word: citations of Zotero, Mendeley, EndNote | `papers.md`, lines 467–473 | **has**: `from_docx/fields.rs` |
| Word: charts and SmartArt as Typst figures | `papers.md`, lines 457–464; `crates/deck-convert/src/paper_from_docx/chart.rs`, `smartart.rs` | **has**: each a drawing, a chart with its numbers in a Typst element, SmartArt as its shapes (`from_docx/graphics.rs`); PowerPoint's too |
| Word: theorems from bold "Theorem 2." | `papers.md`, lines 442–446 | **partly**: heads as decker's export writes them (`from_docx/heads.rs`, with a `SEQ Theorem` field); a head typed by hand was not checked |
| Merge a co-author's Word file as tracked changes | not in the old code | **has** (new): `mergeWord` |
| Import pandoc Markdown | `papers.md`, lines 490–515 | **has**: `decker-convert/src/from_pandoc` |
| Import Typst | `papers.md`, lines 517–548 | **has**: `decker-convert/src/from_typst` |
| Typst project edited as source | not in the old code | **has** (new): `decker-session/src/project.rs` |

### Stage: slides, elements and editing

| Capability | Old | Kit |
|---|---|---|
| New, open, save; import a `.pptx` | `docs/src/keys.md` "Deck" | **has**: `apps/stage/src/commands.ts` |
| Open a `.pptm` (macros left out) | `docs/src/import.md`, line 3 | **has**: read as a `.pptx`, the macros left out |
| Save as; a `.deckz` single file | `keys.md`; `docs/src/reuse.md` | **missing** |
| Thumbnails: go, reorder by drag and Ctrl+Up/Down, several chosen | `docs/src/slides.md` | **has**: `apps/ui/src/parts/slides/Sorter.svelte` |
| Slide menu: new after (with a layout), duplicate, hide, delete | `slides.md` | **has**: `SlideMenu.svelte` |
| New plan slide; plan colors, subsections | `slides.md`, lines 41–54 | **has**: Slide › New plan slide, Insert › Plan (`AddPresetSlide`, `edit/preset.rs`), its panel (`OUTLINE` in `slides/fields.ts`) |
| Sections | `slides.md`, lines 25–40 | **has**: `section` field in the slide panel, Slide › New section; the names stand in the strip of slides, where they fold, choose and rename their section |
| Subsections | `slides.md` | **has**: `inspect.subsection` in the slide panel |
| Speaker notes | `slides.md`, lines 56–62 | **has**: `Notes.svelte` |
| Text box, rectangle, ellipse, line, arrow, picture, table, formula | `keys.md` "Elements" | **has**: `insertTextBox`…`insertFormulaBox` |
| Typst figure element | `docs/src/formulas.md`, lines 46–57 | **has**: Insert › Typst drawing, Plot, Code listing (`ui/src/slides/starters.ts`, CeTZ and cetz-plot bundled), the markup in a box of code |
| Video and animated GIF, playback panel, poster | `docs/src/media.md`, lines 55–65 | **has**: Insert › Video… (copied into the folder), its panel (`VIDEO`: file, poster, plays when shown or on click, loop, sound); plays in Talk |
| Freehand and Bézier paths, point editing | `media.md`, lines 15–37; `apps/deck-app/src/lib/PathTool.svelte` | **has**: Insert › Freehand line, Curve, point by point; Arrange › Edit points (`PathLayer.svelte`, `DrawPath`, `SetPath`); not for a path inside a group |
| Pictures dropped or pasted | `media.md`, lines 41–46 | **has**: `AddPictureData` (`history.md`) |
| Picture crop and mask (ellipse, rounded) | `media.md`, lines 51–54 | **has**: "Shape and crop" in the panel of a picture (`PictureCut.svelte`), in percent; what is left stays in place (`CropPicture`); no cropping by dragging |
| Unused pictures removed on save | `media.md`, line 49 | **partly**: not checked |
| Select, Shift, rubber band, Tab, Escape, Ctrl+A | `docs/src/arranging.md` | **has**: `Canvas.svelte`, `apps/ui/src/slides/keys.ts` |
| Move with snapping and guides (Alt free), nudge | `arranging.md` | **has**: `apps/ui/src/slides/snap.ts` |
| Resize by handles, Shift keeps proportions, several together | `arranging.md` | **has**: `Canvas.svelte` |
| Rotate by the knob (Shift 15°) | `arranging.md` | **has** |
| Align (six ways) | `arranging.md` | **has**: `alignLeft`… |
| Distribute | `arranging.md` | **has**: Arrange › Spread across, Spread down; by the slide with "Align to the slide" (`DistributeOnSlide`) |
| Mirror | `arranging.md` | **has**: Arrange › Mirror left to right, top to bottom |
| Order: front, forward, backward, back | `arranging.md` | **has**: Arrange menu (Mod+], Mod+[, with Shift to the end), and the list of the slide's elements (`Layers.svelte`) with lock and hide |
| Group, ungroup (Ctrl+G, Ctrl+Shift+G) | `arranging.md` | **has** |
| Element names | `arranging.md`, lines 13–18 | **has**: `inspect.name` |
| Right-click menu of an element | `keys.md` | **has**: `CanvasMenu.svelte`, `stage/src/canvasMenu.ts`; also with the menu key or Shift+F10, and one for the empty slide |
| Copy, cut, paste, duplicate (also between presentations) | `arranging.md` | **has**: `decker_slides::edit::Clipboard` |
| Undo, redo, typing grouped | `arranging.md` | **has** |
| Position and size as numbers | `arranging.md` | **has**: `fields.ts` (x, y, width, height, rotation) |
| Typing on the slide (caret, words, mouse) | `docs/src/text.md` | **has**: `decker-session/src/slides/typing.rs` |
| Bold, italic (and underline, strike) of a selection | `text.md` | **has**: Stage's Format menu |
| Size, color, font of selected characters | `text.md`, lines 27–31 | **partly**: font and size by paragraph in the panel; color of characters not offered |
| Paragraph alignment, bullets by level | `text.md` | **has**: `inspect.align`, `inspect.bullet*`; numbers too (`inspect.numbers*`) |
| Vertical alignment, shrink on overflow | `text.md`, lines 36–48 | **has**: `inspect.vertical`, `inspect.shrink` |
| Fill and outline of boxes and shapes | `text.md`, line 50 | **has**: `inspect.fill`, `inspect.stroke` |
| Theme palette swatches in the style bar | `text.md`, line 50 | **missing**: `Style::palette` in the model, not shown |
| Inline formula `$…$` in a text box (Alt+=) | `text.md`, lines 56–66 | **partly**: inline math in the model and source; no way to type one on the canvas |
| Citations `@key` in texts; References box | `docs/src/citations.md` | **partly**: Insert › References and Slide › New references slide (`ElementKind::References`); citations are typed in the source only (`@key` typed on the canvas stays text) |
| Tables: cells typed on the canvas, rows and columns, header row | `docs/src/tables.md` | **has**: `inspect.addRow`…, `inspect.headerRows` |
| Tables: merge cells, cell fill, column widths | `tables.md` | **has**: the Table menu, the right click in a cell, and the cell's part of the panel (`CellPanel.svelte`) |
| Zoom (Fit, 100 %, − +) | `editor.md` | **has**: `zoomIn`, `zoomOut`, `zoomReset` |
| Collapse panels, fold notes | `editor.md` | **has**: `toggleSorter`, `toggleNotes`, `toggleInspector` |
| Source of the presentation beside the slide | not in the old code | **has** (new): `toggleSlideSource`, its file or the Typst of its export |
| Transitions (cut, fade, push), hidden slides | not in the old code | **has** (new) |
| Import warnings listed after an import | `import.md` | **has**: remarks |

### Stage: builds

| Capability | Old | Kit |
|---|---|---|
| Appear on click | `docs/src/steps.md` | **has**: `Builds.svelte` "Appear on next click" |
| Disappear on click | `steps.md` | **has**: `Builds.svelte` "Disappear" |
| Move, grow, spin, fill color, text color steps (drag at a click) | `steps.md`, lines 69–79 | **has**: a drag or a turn on the canvas viewed at a click (`SlideCanvas.svelte`, `PlaceAt`, `RotateAt`); buttons Move, Turn, Color the text and the fields of a step |
| Timeline: drag between clicks, order within a click | `steps.md`, lines 21–37 | **partly**: `Timeline.svelte` lists the builds click by click; a step's click and rank are fields; no dragging |
| On click / with previous / after previous, with the slide | `steps.md`, lines 38–48 | **has**: the step's click and "Starts with / after the step before" (`STEP` in `slides/fields.ts`); "with the slide" is click 0 |
| Duration, delay, easing | `steps.md`, line 70 | **has**: fields of the step |
| Canvas shows All or the slide at click n | `steps.md`, lines 52–57 | **has**: the bar of clicks under the canvas (View › Next click), ▶ in the timeline plays a click in a preview |
| ★ on thumbnails of animated slides | `steps.md`, line 57 | **has**: `Sorter.svelte` |
| A list by paragraph, a table by row or column, a drawing by `step` | not in the old code | **has** (new): `Reveal`, "Comes" in the builds panel |
| A group's steps animate its children | `steps.md`, lines 25–26 | **has**: `decker-slides` `Look` |

### Stage: themes and layouts

| Capability | Old | Kit |
|---|---|---|
| Themes with layouts, a slide uses one; change a slide's layout | `docs/src/layouts.md` | **has**: `UseLayout`, slide panel `inspect.layout` |
| Design view: edit a theme or a layout on the canvas | `layouts.md`, lines 50–60 | **has**: `editLayouts`, `DesignPanel.svelte`, `DesignSorter.svelte` |
| New layout from usual dispositions, new theme, rename, delete | `layouts.md`, lines 62–68 | **partly**: `newLayout`, `newTheme`, `deleteDesign`, the name in `DesignPanel.svelte`; a new layout always starts with a title and a text, the other usual dispositions (`Preset`) are not offered |
| Placeholders: add, rename, style, prefix | `layouts.md`, lines 80–107 | **partly**: outlined on the layout's page, added, removed, placed and styled from the panel (`Places.svelte`); not renamed, not dragged on the page |
| Overrides of a layout: shown, ↺ back to theme, ⇪ to theme, reset all | `layouts.md`, lines 92–98 | **missing** in the window |
| Hide the theme's elements | `layouts.md`, line 109 | **has**: `design.hideTheme` in the panel of a layout |
| Theme fonts and colors (font, size, color, accent, background) | `layouts.md`, lines 130–150 | **has**: `inspect.designFont`, `inspect.accent`… |
| Palette of swatches | `layouts.md`, line 132 | **partly**: in the model, no field |
| Variables `{{section}}`, `{{slide}}`, `{{slides}}`, `{{title}}`, `{{date}}` | `docs/src/variables.md` | **has**: `decker-typeset/src/slides/variables.rs` |
| `{{deck}}` | `variables.md` | **partly**: renamed `{{presentation}}`; `{{date}}` is now the title block's date, not today's |
| Joined variables `{{section, " \| ", subsection}}` | `variables.md`, lines 20–32 | **has**: `variables.rs` (`items`, `joined`) |
| Variables listed in the panel, inserted by a click | `variables.md`, line 18 | **has**: the panel of a layout or theme being edited (`Variables.svelte`); Insert › Slide number, Date, Footer put them on the layout (`AddField`) |
| Save a layout to a `.deck_layout` folder, load one | `layouts.md`, lines 158–180 | **has**: files of layouts `.dkl`: `saveLayouts`, `applyLayouts`, `newFromLayouts` |

### Talk and presenting

| Capability | Old | Kit |
|---|---|---|
| Audience fullscreen on the second screen, presenter view | `docs/src/presenting.md` | **has**: `apps/talk`, `talk/src-tauri/src/lib.rs` |
| Present from Stage (F5, Shift+F5 from this slide) with the presenter view | `presenting.md` | **has**: Stage starts Talk on its own session, unsaved changes included, and shows the slide the talk stopped at (`stage/src/talk.ts`, `decker-host/src/pipes.rs`) |
| Next, previous, first, last, digits and Enter | `presenting.md` | **has**: `apps/ui/src/slides/present.ts` |
| Black screen (B, `.`) | `presenting.md` | **has** |
| White screen (W, `,`) | `presenting.md` | **has**; also freeze (F) and back to where I was (R) |
| Pointer (P, button) | `presenting.md` | **has**: L tapped or held, or the Laser of the tools |
| Pen (D), erase (C) | `presenting.md` | **has**: pen (P, D), highlighter (H), eraser (E), undo (Ctrl+Z), clear (C); mouse, stylus pressure, touch; live for the audience, kept per slide for the talk, never saved (`ui/src/parts/talk/`) |
| Current and next, notes larger and smaller, clock, timer, strip | `presenting.md` | **has** |
| Section shown in the presenter view | `presenting.md`, line 9 | **partly**: not checked |
| Build animations played (moves, size) | `docs/src/rendering.md` | **has**: played in layers (`LayeredSlide.svelte`) |
| Videos play, loop, sound | `media.md` | **has** |
| Present any PDF (`decker-viewer`), notes from `talk.notes.md`, edited there | `docs/src/viewer.md`; `apps/deck-viewer` | **has**: pages drawn by hayro in the host, links, Beamer's notes on the right half (`decker-typeset/src/pdf_pages.rs`, `decker-host/src/talk.rs`) |
| Formulas in notes typeset | not in the old code (notes were plain) | **partly**: shown as written (`history.md`) |

### Presentation outputs and inputs

| Capability | Old | Kit |
|---|---|---|
| PDF one page a slide, with bookmarks | `docs/src/export.md`, lines 6–21 | **has**: `exportPdf`, Handout; `decker-typeset/src/slides/page.rs` |
| PDF one page a click | `export.md` | **has**: `exportPdf`, Talk; `decker typeset --clicks` |
| PDF handout with notes | `export.md`, lines 12–13 | **has**: `exportPdf`, With speaker notes; `decker typeset talk --with-notes`; `decker-typeset/src/slides/notes_page.rs` |
| `name.notes.md` written beside the PDF | `export.md`, lines 18–19 | **has**: `decker typeset talk --per-click --notes`; the window does not write it (it could replace notes the person wrote in Talk) |
| Selectable, searchable text in the PDF | `export.md`, lines 21–25 | **has**: typeset by Typst, text is text |
| PowerPoint export: layouts, placeholders, notes, pictures with crop, shapes, tables, groups, rotation, videos, builds, sections | `export.md`, lines 34–60 | **has**: `decker-convert/src/pptx` (transitions too) |
| PowerPoint export: formulas and figures as pictures with their source kept | `export.md`, lines 44–47 | **has**: `pptx/elements.rs` |
| PowerPoint export: shrink scale (`normAutofit fontScale`) | `export.md`, line 41 | **has**: the size reached, in the steps PowerPoint takes |
| PowerPoint import: masters as themes, placeholders, text, pictures, shapes, tables, groups, videos, notes, sections, builds | `docs/src/import.md` | **has**: `decker-convert/src/from_pptx` (transitions too) |
| PowerPoint import: table styles baked in; symbol fonts (Wingdings) to Unicode | `import.md`, lines 30–35, 25–28 | **has**: `from_pptx/table_styles.rs` (in colors of the theme), `symbol_fonts.rs` (Word too) |
| Typst project of a presentation | `export.md`, lines 62–92 | **has**: `exportTypst` in Stage, `decker export talk --to typst` (`decker-convert/src/typst_project.rs`) |
| SVG of each slide | `docs/src/converter.md` (`render`) | **has**: `exportSvg`, `exportPng`, `decker export talk --to svg` (or `png`) |
| Insert slides from another presentation | `docs/src/reuse.md` | **has**: `slidesFrom` (thumbnails, several at once, their look or ours), from a `.dks`, a folder or a `.pptx`; pictures, videos, drawings, notations, entries and definitions come along (`decker-session/src/slides/{reuse,carry}.rs`); Python `insert_from` |

### Formulas, notations, bibliography (shared)

| Capability | Old | Kit |
|---|---|---|
| Typst math typeset everywhere; LaTeX habits `\alpha` in text | `formulas.md`, `text.md` | **partly**: Typst math has; `\alpha` read as `alpha` not checked |
| `notations.toml` read, notations in formulas, acronyms in text | `notations.md` | **has**: `decker-science/src/notations` (same file format; outputs byte for byte the old ones, `decker-science/tests/old_outputs.rs`) |
| Notation lists in documents (`#notation-nomenclature`) | `notations.md` | **has**: `Listing::Symbols`, `Acronyms` |
| Notations written as a Typst module and as LaTeX (nomencl/acro, glossaries) | `notations.md`, lines 177–211 | **has** in the library (`notations/latex`); used by the LaTeX export; `decker notations --to` writes one alone |
| LaTeX preamble imported into notations | `notations.md`, lines 150–175 | **has**: "Import from LaTeX…" in the panel: paste or choose a `.tex`/`.sty`, review (new, same, conflict, cannot convert, with the reason), choose, add as one step; reads `\newcommand`, `\def`, `\DeclareMathOperator`, `\newacronym` (`decker-convert/src/from_latex/macros.rs`). At the command line: `decker notations --import` |
| Notations of a presentation: language, tags, preamble `#let` | `notations.md`, `formulas.md` | **has**: the Notations panel of Stage is that of Write (`toggleNotations`; `decker-session/src/slides/notations.rs`), with its languages, tags and library; a list of the symbols used (`type = "symbols"`, new); `Settings::preamble` |
| A `typst/` folder of modules importable by formulas | `formulas.md`, lines 25–44 | **partly**: files of the folder are readable by Typst (`decker-typeset/src/files.rs`); no import command |
| Bundled CeTZ, cetz-plot, oxifmt | `formulas.md`, lines 46–60; `crates/deck-typst/packages` | **has**: `decker-typeset/packages/preview/` embedded by `build.rs`; `@preview/...` served from it only (`src/packages.rs`); a package not bundled is refused in words, never fetched |
| `fonts/` folder of a document or presentation | `text.md`, lines 68–70 | **has**: `.ttf`, `.otf`, `.ttc`, `.otc` of `fonts/` are loaded per compilation (`Files::fonts`); a font a layout names that is missing is a warning naming it and the one used instead (`fonts.rs`) |
| Bundled fonts (DejaVu Sans, Libertinus, New Computer Modern, DejaVu Sans Mono; the kit adds Fira Sans and Fira Math) | `text.md` | **has**: `decker-typeset/template`, `typst-assets` |
| Bibliography: `.bib` read, mended when Typst refuses an entry | `papers.md`, lines 379–383 | **has**: `decker-typeset/src/mend.rs` |
| Hayagriva `.yml` bibliography | `citations.md`, line 9 | **has**: its keys are read for completion and checks (`decker-science/src/bib/keys.rs`); Typst reads the file |
| Citation styles by name; a CSL file | `citations.md` | **has**: `decker-science/src/csl.rs` |

### Command line

| Old command (`deck-convert`) | Kit (`decker`) |
|---|---|
| `import talk.pptx [-o]` | **has**: `decker import talk.pptx [-o]` |
| `export talk.deck [-o]` (PowerPoint) | **has**: `decker export talk --to powerpoint [-o]` |
| `pdf [-o] [--steps \| --notes]` | **has**: `decker typeset talk [--edition talk] [--per-click, --with-notes, --per-page 4] [--notes]` |
| `typst talk.deck` (presentation as Typst project) | **has**: `decker export talk --to typst` |
| `render talk.deck` (SVG per slide) | **has**: `decker export talk --to svg` |
| `info talk.deck` | **has**: `decker info talk` (documents too) |
| `layouts talk.deck` | **has**: the last line of `decker info talk` |
| `copy other.deck 2,5-7 talk.deck [--at]` | **has**: `decker copy other talk --slides 2,5-7 [--after]`, also from `.pptx` and `.dkl` |
| `pack`, `unpack` (`.deckz`) | **has**: `decker pack`, `decker unpack` (`.dkw`, `.dks`, `.dkl`) |
| `notations file.toml [-o .typ\|.tex] [--glossaries] [--definition] [--language] [--tag]` | **has**: `decker notations file --to latex, typst, latex-table, typst-table, decker [--group]`; not glossaries-extra, another defining command, a language or tags |
| `notations-import preamble.tex [--into] [--style] [--group] [--acronym-group] [--language]` | **has**: `decker notations file --import preamble.tex [--replace]`; the style and the groups are chosen in the window |
| `paper-pdf` | **has**: `decker typeset` (also `--typst` to print the source) |
| `paper-latex [--compile]` | **partly**: `decker export --to latex`; no `--compile` |
| `paper-typst` | **has**: `decker export --to typst` |
| `paper-pandoc` | **has**: `decker export --to pandoc` |
| `paper-docx` | **has**: `decker export --to word` |
| `paper-import` (`.tex`, `.docx`, `.md`, `.typ`) | **has**: `decker import` |
| `paper-layout` (list, read from `.tex`/`.typ`/`.docx`/`.dotx`, write `.tex`/`.typ`/`.dotx`, `--into`) | **missing** |
| (none) | new: `decker check`, `decker serve`, `decker import --tally` |
| Built without Typst (`--no-default-features`), a smaller program | **missing**: Typst is always built in; the design does not say whether this is wanted |

### Python package and macros

| Capability | Old | Kit |
|---|---|---|
| `decker` package (`decker-slides` on PyPI): `new`, `load`, `save`, slides, elements, layouts | `python/decker/__init__.py`, `docs/src/python.md` | **partly**: `decker-kit` (`kit/python`) opens, edits and exports documents and presentations (slides, elements, layouts, selection), and reads entries and notations; not published |
| `add_text`, `add_math`, `add_shape`, `add_image`, `add_video`, `add_figure`, `add_table`, `add_outline`; `appear`, `disappear`, `move_to`, `color_at` | `python.md`, lines 104–119 | **has**: `Slide.add_text`, `add_math`, `add_shape`, `add_image`, `add_video`, `add_figure`, `add_table`, `add_outline`, `add_references`; `Element.appear`, `disappear`, `move_to`, `color_at`, checked, each one step of undo (`kit/python/decker_kit/_builds.py`) |
| `add_plot`, `add_bars`, `Series` (CeTZ figures from data) | `python.md`, lines 46–74 | **partly**: dropped for CeTZ; `decker.plot` sizes a matplotlib figure to the text width |
| `python -m decker run macro.py talk.deck [--slide] [--dry-run]`, `info`, `decker-py` | `python.md`, lines 33–42 | **partly**: `python -m decker_kit run macro.py folder [--dry-run]` runs a macro against a folder; no `--slide`, no `info`, no `decker-py` |
| Macros from the editor (`scripts/`, Run script…, one undo step, `decker.current()`) | `python.md`, lines 78–100; `apps/deck-app/src-tauri/src/scripts.rs` | **has**: Macros menu in Write and Stage (list, run, Stop, New macro…, Open macros folder, interpreter), `decker.current()`, one undo step per run, rollback on failure, traceback panel, consent once per document folder; no "Run file…" (`kit/crates/decker-host/src/macros`, `kit/apps/ui/src/parts/macros`) |
| `DECKER_PYTHON`, `DECKER_PYTHONPATH`; the package shipped in the app's resources | `python.md`, lines 98–100; `apps/deck-app/src-tauri/tauri.conf.json` | **has**: `DECKER_PYTHON`, `DECKER_PYTHONPATH`, the `python` setting in `settings.toml`, `.venv` of the document; Write and Stage ship the package as a resource (`tauri.conf.json`) |

### Collaboration and history

| Capability | Old | Kit |
|---|---|---|
| Comments and tracked changes | see Write | **has** |
| Versions: save, list, compare as tracked changes, go back | not in the old code | **has** (new): `decker-history`, `Versions.svelte`; presentations too, without comparing |
| Share, send, receive, join; three-way merge on blocks | not in the old code | **has** (new): `decker-history/src/share.rs`, `Sharing.svelte` |
| Several documents and windows at once | old: one deck and one document per process (audit) | **has**: `decker-host` |

### Old files

| Capability | Old | Kit |
|---|---|---|
| Open a document `paper.md` | `papers.md`, lines 550–705 | **dropped**: design.md, lines 11–12 ("Files written by the old version need not open in the new one"). Checked: the Kit wants `document.md`; renamed, `examples/report/paper.md` typesets nothing (its drawing `figures/tank.fig.json` is "unknown image format", and `Table: …` captions are not read, so `@tab:speeds` is unknown); a header with `math_preamble` or `[bibliography]` is refused (`decker-doc/src/format/header.rs`, `deny_unknown_fields`). `decker import paper.md` reads it as pandoc Markdown and mangles it (the TOML header becomes text, Typst formulas are read as LaTeX: `$o m e g a^2$`). |
| Open a presentation `talk.deck/deck.json` (format version 4, older ones migrated) | `docs/src/format.md` | **missing**, under the same line of the design: no reader of `deck.json` in the Kit |
| Open a `.deckz` | `reuse.md` | **missing** |
| A drawing `.fig.json` | `papers.md`, lines 723–736 | **missing**: drawings are now `.drawing` folders with a `presentation.toml` |
| A `.deck_layout` folder | `layouts.md` | **missing** |
| `notations.toml` | `notations.md` | **has**: same format; `examples/notations.toml` placed in an imported document typesets with no remark |
| `.bib` files | `citations.md` | **has** |
| Old fixtures: `tests/fixtures/fixture.pptx` | `tests/fixtures` | **has**: `decker import` gives 2 slides, `decker check` 0 remarks |
| Old example `examples/latex-article/article.tex` | `examples/latex-article` | **has**: imports with 0 remarks, typesets 2 pages |
| A migration path | — | **missing**. Possible routes today, while the old program still builds: old document → old `paper-pandoc` → Kit `decker import` (loses Typst-only content: raw Typst, drawings become SVG pictures); old deck → old `export` to PowerPoint → Kit `decker import` (loses plans, subsections, prefixes, a layout's own fonts, CeTZ figures as pictures). Neither was tried end to end. |

## What the switch itself must change

The switch moves `kit/` to the root and deletes `crates/`, `apps/`, `python/`, the old
`docs/src/` and the root `tests/`. These refer to old paths and break or become wrong.

**Continuous integration** (`.github/workflows/ci.yml`):

- Job `check`: `npm ci`/`check`/`build` in `apps/deck-app` and `apps/deck-viewer`, then
  `cargo fmt`/`clippy`/`test` at the root workspace (`Cargo.toml` lists `crates/deck-*`,
  `apps/deck-app/src-tauri`, `apps/deck-viewer/src-tauri`). Delete; the `kit` job, with
  `bash check.sh` and `workspaces:` without `kit`, replaces it.
- Job `kit`: `workspaces: kit` and `bash kit/check.sh` become the root.
- Job `kit-e2e`: `working-directory: kit` and `kit/apps` become the root and `apps`.
- Job `e2e`: drives the old app with `tests/e2e/run.sh` (WebDriver, `apps/deck-app`).
  Delete; the Kit's browser tests (`apps/*/e2e`, Playwright) replace it. The old e2e also
  started the real app with `tauri-driver`; the Kit's `npm run smoke` does that for Write
  only and is not in CI.
- Job `python`: tests `python/tests`. Delete, or keep if the package is kept (gap 13).
- Job `licenses`: `cargo-deny` on the root workspace, with the root `deny.toml`. **The
  Kit's dependencies have never been checked by it** (the root workspace does not include
  `kit/`). New since the old code: `git2`/`libgit2-sys`, `openssl-sys` (Linux), `codex`,
  `ts-rs`, `typst-assets` fonts. Run `cargo deny check licenses sources` in `kit/` before
  the switch.

**Installers** (`.github/workflows/release.yml`): builds `apps/deck-app` and
`apps/deck-viewer` with `npx tauri build`, collects `target/release/bundle/…`. It must
build `apps/write`, `apps/stage` and `apps/talk` instead: three installers, named
"decker Write", "decker Stage", "decker Talk" (`tauri.conf.json`, identifiers
`org.decker.write`, `org.decker.stage`, `org.decker.talk`; the old one was
`org.decker.app`, so an installed old decker is not replaced by them). The viewer's
installer disappears (gap 11). The Windows GNU build with conda (`conda/environment-windows.yml`,
root `.cargo/config.toml`) was never run on the Kit in CI: the Kit's `build.rs` files
handle `windows-gnu`, but `libgit2-sys` compiles C (with conda's gcc) and that is
untested. The Kit's `tauri.conf.json` files bundle no resources; the old one shipped
`python/decker/`.

**Python** (`.github/workflows/pypi.yml`, `python/pyproject.toml`): publishes
`decker-slides` from `python/`. Delete with `python/`, or rewrite (gap 13).

**Manual and site** (`.github/workflows/docs.yml`, `docs/book.toml`, `docs/src/`): builds
the mdBook manual of the old app, checks `docs/gen_keys.py` (reads
`apps/deck-app/src/lib/Help.svelte`) and `docs/diagrams/generate.py`, and runs
`cargo doc -p deck-core -p deck-convert -p deck-typst` for the API pages, published to
GitHub Pages. Every page of `docs/src/` describes the old app (`.deck` folders,
`deck-convert`, `paper.md`, the old menus); `docs/screenshots` and
`docs/src/images/screens` show it. **The Kit has no user manual**, only the developer
guide (`docs/dev/`). The switch needs a new manual (or the site switched off), new
screenshots, `cargo doc` of the `decker-*` crates, and `gen_keys.py` rewritten to read the
command registries (or dropped: the registry is meant to feed a help page).

**Paths inside the Kit that name `kit/`**: `docs/dev/building.md` ("Everything here is run
in the folder `kit/`", lines 3, 10, 31, 34, 47–48, 54, 80, 97), `kit/check.sh` comments,
`kit/apps/*/vite.config.ts` comments, `kit/tests/arxiv/*.sh` usage lines,
`.gitignore` (`/kit/target`, `kit/apps/*/src-tauri/gen/`). The scripts themselves use
paths relative to their own place, so they keep working. `kit/apps/README.md` mentions
only `ui/` and `write/`. Doc comments citing the old code
(`decker-science/tests/old_outputs.rs` names `crates/deck-core/src/notations.rs`) become
history.

**Folders that collide**: the root `tests/` (old `e2e/`, `fixtures/fixture.pptx`) and
`kit/tests/` (`corpus/`, `arxiv/`); `rustfmt.toml` exists in both (compare before
keeping one); `Cargo.toml` and `Cargo.lock` of both. Keep `fixture.pptx` (it imports
cleanly) by moving it into `tests/corpus` or an e2e folder.

**Other files at the root**:

- `README.md`: everything is old: "Keynote Editor and Renderer", the `.deck` format, the
  `deck-convert` commands, `apps/deck-app`, `DECKER_OPEN`/`DECKER_PRESENT`, the viewer,
  the presenting keys W, P, D, C (not all in Talk), Python macros, the roadmap. To rewrite
  for the Kit (design.md, line 360: "docs and README present the Kit"), and not promise
  what the Kit lacks (white screen, pen, PDF viewer, Python, `.deckz`).
- `THIRD-PARTY.md`: DejaVu Sans is said to be in `crates/deck-typst/fonts/`; it is now in
  `crates/decker-typeset/template/`. The CeTZ packages are listed (gone unless gap 7 is
  done). The Hunspell dictionaries' licences (`crates/deck-spell/dictionaries`, SCOWL and
  MPL 2.0) go with them. JavaScript dependencies are said to be in
  `apps/deck-app/package-lock.json`; they are in `apps/package-lock.json`.
- `LICENSE-MIT`, `LICENSE-APACHE`: stay; the Kit's crates declare `MIT OR Apache-2.0`.
- `branding/install_icons.py`: writes icons into `apps/deck-app` and `apps/deck-viewer`
  (line 23); point it at `apps/write`, `apps/stage`, `apps/talk` (they have their own
  icons already).
- `conda/environment-*.yml`: comments name `docs/src/running.md`, which does not exist;
  `mdbook` is listed for the old manual.
- `examples/`: `report/paper.md` and `report/figures/tank.fig.json` are in the old format
  (they do not open in the Kit); `latex-article/` and `notations.toml` work. Convert
  `report/` to a `document.md` folder, and drop `preamble.tex` or keep it for a
  LaTeX-to-notations import if one is written.
- `docs/design/audit-2026-12.md`, `docs/diagrams/`: history and old diagrams.

**Old files of users**: see "Old files" above. The design lets them go (line 11); if they
are to come over, the converter must be written **before** the old code is deleted, as it
is the only reader of `deck.json` (`crates/deck-core/src/model.rs`) and `paper.md`
(`crates/deck-core/src/paper/markdown.rs`), or a last old release must stay downloadable
with its pandoc and PowerPoint exports as the route.

## Could not determine

- **Whether the Kit builds on Windows with the GNU toolchain and conda**, as the old
  installers did: no CI job does it, and `libgit2-sys` and `openssl-sys` were not built
  that way here.
- **Licences of the Kit's dependencies** under `deny.toml`: `cargo deny` was not run (it
  is not part of the reading allowed for this audit).
- **The migration routes** through the old program's pandoc and PowerPoint exports were
  not run: building the old program with Typst takes long. What each loses is read from
  the documentation of both sides.
- **Small behaviours not checked in the code**: whether panel sizes are remembered,
  whether unused pictures are removed on save, whether the presenter view names the
  section, Word paragraphs starting with a bold "Theorem 2." typed by hand read as
  theorems, `\alpha` in a slide's formula read as `alpha`. They are marked **partly**
  above, which may be too low or too high.
- **Speed on long documents** against the old app: the Kit measures 60 ms a keystroke on
  19 pages (`history.md`); the old app was not measured (audit, "Not covered").
- The `decker` binary used for the checks above was the one built in the main checkout on
  9 December (from a commit near `2871387`), not built from this commit.
