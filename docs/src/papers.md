# Written documents

decker is growing a word processor for papers and technical reports, beside the slide editor.
A document is typeset by Typst for the screen and the PDF, and exported to **LaTeX** with the
class a journal or an institution asks for.

> **In progress.** The editor types, styles and lays out a document, and exports it; the
> file format, the PDF, the LaTeX export and the layouts also work from the
> [command line](converter.md). What is still to come is listed in the [roadmap](roadmap.md).

## The editor

**File ▸ New document** (or **New document** on the start screen) opens a written document in
place of the slides; **File ▸ Open document…** takes the `paper.md` of a document's folder,
and **Open .deck folder…** recognises a folder that holds one. **File ▸ Close document**
goes back to the presentations.

The pages are shown as they will print: Typst typesets them again after every keystroke.
Click in the text and type.

| Key | What it does |
| --- | --- |
| Arrows, Home, End | Move the caret; with Ctrl, by word and to the ends of the text |
| Shift + a move | Select; a double click selects a word, a triple click the block (in a table, the cell) |
| Enter | A new paragraph; after a section title, a paragraph; on an empty list item, out of the list |
| Backspace at the start of a block | Joins it to the one before (a title or a list item first becomes a paragraph) |
| Tab, Shift+Tab | In a list: one level deeper, or back. In a table: the next cell, or the one before |
| Ctrl+B, Ctrl+I, Ctrl+U | Bold, italic, underline |
| Ctrl+Shift+=, Ctrl+= | Superscript, subscript |
| Ctrl+Shift+X, Ctrl+Shift+K | Strikethrough, small capitals |
| Ctrl+Shift+H | Highlight, as with a marker pen (the **Highlight** button) |
| Ctrl+Alt+1, 2, 3, Ctrl+Alt+0 | Section, subsection, subsubsection; back to a paragraph |
| Ctrl+C, Ctrl+X, Ctrl+V | Copy, cut, paste, with the formatting (see below) |
| Ctrl+Shift+V | Paste as plain text: pasted lines become paragraphs |
| Ctrl+Z, Ctrl+Y | Undo, redo: a word typed is one step |
| Ctrl+F, Ctrl+H | Find, find and replace |
| Ctrl+S, Ctrl+Shift+S | Save, save as |
| Ctrl+Enter | A page break: the text after the caret starts a new page |
| Ctrl+Shift+G | Word count |

In the text, `$x^2$` is a formula, `@eq:dispersion` a reference to a labelled block,
`@key` a citation and `^[A remark.]` a footnote, as in the file (see
[In the text](#in-the-text)). Typing `@` offers the labels and the bibliography's keys:
the arrows choose, Enter or Tab takes one, Escape closes the list. A formula, a footnote or
a name is typeset as soon as it is closed, and shows as its source again, in blue, while the
caret is inside it.

**Appendices**: with the caret in a section title, tick *Appendices start here* in the
panel on the right. That section and the next ones are lettered (A, B…, their subsections
A.1, A.2…), a reference to them reads *Appendix A*, and equations numbered by section
become (A.1). The exports follow: `\appendix` in LaTeX, lettered headings in Word.

**Front matter**: a thesis or a book numbers its first pages (the title page, the abstract,
the acknowledgements, the contents) i, ii, iii… and its main matter 1, 2, 3…. Tick *Front
matter numbered i, ii, iii* in the Layout tab: the main matter starts at the first level 1
heading that is numbered (give the headings of the front matter no number), on a page of its
own, numbered 1. Tables of contents and the index show the pages so numbered. LaTeX gets
`\pagenumbering{roman}` and `\pagenumbering{arabic}` (and the import reads them, or a book's
`\frontmatter` and `\mainmatter`, back); Word a section for the front matter, numbered in
roman numerals; pandoc has no such numbering, and its export says so.

A click on the **caption** of a figure or a table puts the caret in it: it is typed,
selected and styled like any text (Enter goes on in a paragraph after the block). A click
elsewhere on a figure selects it, with its settings on the right; a caption that is still
empty is written there first, or, for a table, just under it on the page.

A click in a **cell of a table** puts the caret there, and the cells are typed, selected
and styled on the page. Tab goes to the next cell and Shift+Tab to the one before; Enter
goes down the column; after the last cell, both add a row. Home and End stay in the cell,
Backspace and Delete too: a selection over several cells empties them and keeps the table.
What a spreadsheet copies (cells separated by tabs, a line per row) is pasted over the
cells from the caret on, in new rows when the table is too short; what is past its last
column is left out. Rows and columns are added and removed in the panel on the right, which
shows the table while the caret is in it: at the cell of the caret (or one clicked in the panel), a row is
added under that cell's row and a column right of its column, and **−** removes its row or its
column (at the end of the table when no cell is picked); merged cells follow, and grow over a
row or a column added across them. The panel also shows where each column is aligned left, centred or
right (numbers read best on the right): `l`, `c`, `r` columns in LaTeX, justified cells in
Word, colons in Markdown, read back from LaTeX's column specification and Word's cells.
A column is as wide as its text, or given a **width** in the panel, in percent of the text's
width (its text then wraps): `table(columns: (30%, auto))` in Typst, `p{0.3\linewidth}` in
LaTeX (read back on import), a column of that width in Word, `widths=30%,auto` in Markdown.
**Merged cells**: in the panel, click a cell then shift-click another to pick the cells
between them, and **Merge cells** makes them one cell over several rows and columns (their
text goes into the first, the others are emptied; a merge over another takes it in);
**Split cells**, on a merged cell, undoes it. The caret, Tab and the arrows pass over the cells merged into another. In Markdown the merges are written as
spreadsheet ranges on the caption line (`{span=B1:C1,A2:A3}`); they are `table.cell(colspan,
rowspan)` in Typst, `\multicolumn` and `\multirow` in LaTeX, merged cells in Word, and come
back from LaTeX and Word. A merge does not cross the line under the header row on the page.
Escape, from the text of a table or of a figure,
selects the block itself: Ctrl+C then copies it whole, and Delete removes it.

**Copy and paste** keep what is copied. Inside decker, a selection goes with its styles,
titles, lists, formulas, equations, figures and tables; a selected block (an equation, a
figure, a table) is copied whole, and pasted after the block selected or at the caret. A
label already used in the document is renamed on the copy (`eq:energy` becomes `eq:1`).
Several pasted blocks split the paragraph the caret is in: the first joins what is before
the caret, the last what is after it. Pasted in an empty paragraph, a title stays a title.

To other programs, the clipboard carries both formatted text (titles, bold and italic,
underline, strikethrough, superscripts and subscripts, small capitals, highlighting, colours, lists and tables, read by Word, LibreOffice, mail programs) and plain text, with
formulas as their source between dollars and table cells separated by tabs, as a
spreadsheet reads them.

From other programs (Word, a web page, a spreadsheet), titles, lists, tables, bold,
italic, underline, strikethrough, superscripts, subscripts, small capitals and highlighting are kept; fonts, sizes, colours and pictures are not, so that the text takes the
layout of the document. Ctrl+Shift+V pastes the text only.

**Word count**: the status bar shows the pages and the words of the text; a click on it
(or Ctrl+Shift+G) gives the count by part, in words and characters: the text (headings,
paragraphs, lists), the abstract, the footnotes, and the captions and tables, the parts
journals count or leave out as they choose, with those of the selection when there is one.
A formula in the text counts as one word and a link as its words; display equations, the
title block and the list of works cited do not count. The numbers of headings, paragraphs,
equations, figures, tables and citations follow.

**Find and replace** (Ctrl+F, or the magnifying glass): the occurrences are marked on the
pages as you type what to find, Enter goes to the next one and Shift+Enter to the one
before, **Aa** tells capitals from small letters. The search reads the text as it is in the
file, so it also finds in formulas, captions, the cells of tables and Typst blocks (the block is then selected,
its source on the right), and `@fig:` finds the references to figures. **Replace** changes
the occurrence shown and goes to the next; **Replace all** changes them all, as one step to
undo. The new text takes the style of what it replaces. The title block is not searched.

The toolbar's first menu says what the block under the caret is and changes it: paragraph,
section, subsection, list, equation. **Equation**, **Figure**, **Drawing**, **Table**, **Listing** and **Typst** add a
block after the caret. These blocks are selected with a click and changed in the **Block**
tab on the right: the source of an equation (Typst math, typeset as you type), a figure's
file, width and caption, a table's cells, the label `@…` refers to, the numbering. A block
Typst cannot typeset is shown as its source with the error, and listed under **Problems**
in the outline.

**Theorems**: the block menu turns the paragraph of the caret into a theorem, a lemma, a
proposition, a corollary, a definition, a remark, an example or a proof. Its text is typed on
the page like a paragraph's; its kind and its name (*Theorem 1 (Stokes).*) are set in the
Block tab. All but proofs share one number (Theorem 1, Lemma 2, Definition 3) and take a
label (`thm:main`) that `@thm:main` refers to (*Theorem 1*); theorems, lemmas,
propositions and corollaries are set in italics, a proof ends with a square. Enter at the
end goes on in a paragraph after it. The LaTeX export writes `\begin{theorem}[Stokes]` with
amsthm, declaring with `\newtheorem` only the environments the class does not have (the
classes of Springer and the ACM have theirs); the Word export writes the number as a
`SEQ Theorem` field that references follow; the export for pandoc a div
`::: {.theorem #thm:main}` with its head, and links for the references. A LaTeX theorem
environment of one paragraph comes back as a theorem, and so does a Word paragraph that
starts with a bold *Theorem 2 (Stokes).* or *Lemme 3.*, or an italic *Proof.*

A **quotation** is a paragraph set off from the text, indented on both sides: *Quotation* in
the block menu. Enter goes on in another paragraph of the quotation; Enter in an empty one
leaves it. It is written `> text` in `paper.md` and for pandoc, `\begin{quote}` in LaTeX and
in the *Quote* style of Word; the `quote`, `quotation` and `displayquote` environments of
LaTeX, Word's *Quote* and *Intense Quote* and pandoc's *Block Text* styles come back as
quotations.

**Paragraph styles of your own**: a note, a key point, an epigraph, a box of exercises… Their
look is written in Typst, in the **Typst definitions** of the Layout tab: a function of one
argument, the text, is a style.

```typst
#let note(body) = block(fill: luma(240), inset: 8pt, radius: 3pt)[*Note.* #body]
#let epigraph(body) = align(right, block(width: 60%, emph(body)))
```

Each such function is then an entry of the block menu: the paragraph of the caret takes the
style, and is set as `#note[…]`. Enter goes on in the style; Enter in an empty paragraph of
it leaves it. A paragraph of a style is written `::: {custom-style="note"}` in `paper.md` and
for pandoc (which gives a Word file that style), an environment in LaTeX (`\begin{note}`,
defined as a plain paragraph unless the class or the preamble defines it: style it there), a
paragraph style of that name in Word. They come back from each: environments the document
defines without arguments (`\newenvironment{note}{…}{…}`), Word's styles of the document's
own (a style more paragraphs are in than in Normal is the text's, and stays plain), pandoc's
`custom-style` divs, and calls of a function of the Typst document's definitions. A style
read from another format is defined as a plain block, `#let note(body) = block(body)`, for
you to give it its look; a style no longer defined is set as a plain paragraph.

**Character styles of your own**: a term, a name of software, a key word. The same functions
apply to words within a paragraph, `#let term(it) = text(fill: blue, it)` say: select the
words and pick the style from the **Character style** menu of the toolbar (shown once the
definitions have such a function; *No character style* takes it off). The words are set as
`#term[…]`, written `[words]{custom-style="term"}` in `paper.md` and for pandoc, `\term{…}`
in LaTeX (defined as the text as it is, `\providecommand{\term}[1]{#1}`, unless the class or
the preamble defines it; a name with other characters than letters is written
`\csname key-point\endcsname`), and a character style of that name in Word. They come back
from each: commands of one argument the LaTeX document defines for its text (read with the
look their definition gives), Word's character styles of the document's own, pandoc's
`custom-style` spans, and calls of a Typst document's functions within a paragraph. A
character style read from another format is defined as the text as it is, `#let term(it) = it`.

A **listing** is code shown as it is, in a monospace font on a grey ground: a program, an
algorithm, a configuration file. Its code and its language are typed in the Block tab (Tab
indents by four spaces; the language colours its syntax: `python`, `c++`, `rust`, `julia`,
`latex`…, empty for plain text), its caption on the page, like a figure's. With a label
(`lst:solver`) it is numbered and `@lst:solver` reads *Listing 1*. The LaTeX export writes
it with the `listings` package (`\begin{lstlisting}[language=Python, caption=…, label=…]`),
the Word export as paragraphs of the *Source Code* style with a numbered caption, the
export for pandoc as a fenced block `{#lst:solver .python caption="…"}`; LaTeX
`lstlisting`, `minted` (and its `listing` float) and `verbatim`, and Word's *Source Code*
paragraphs, come back as listings.

The **Document** tab holds the title block (title, authors and their affiliations, abstract,
keywords, date, language) and the bibliography: **New bibliography** or **Import…** (a
`.bib` file, copied into the document's `typst/` folder), the citation style (one of
Typst's, or a journal's own: **Style from a CSL file…** copies a `.csl` file, such as those
of the Zotero style repository, into `typst/`, and the list calls it by its title), and **Edit
bibliography…**, the same [manager](citations.md) as in a deck (search, add, edit, paste
BibTeX, **Cite** types the key at the caret). Below it, the **Notations**: **New notations**
or **Import…** (a `.toml` file, copied as the document's `notations.toml`), the list of the
entries (a click types a notation as `$name$`, an acronym as `@name`, at the caret), the
language and the tags the document reads them with, and **Manage notations…**, the same
[manager](notations.md) as in a deck (notations, acronyms, styles, groups, languages, import
from and export to LaTeX). Renaming an entry there renames it in the text. **Insert the
list of Symbols** or **Acronyms** puts the list after the block of the caret: the notations
with their descriptions and units, or the acronyms with their long forms, by group. It is a
block of Typst markup (`#notation-nomenclature()`, `#notation-acronyms()`; give it another
title with `title: [Symbols]`, or none with `title: none`), written for LaTeX as nomencl's
and acro's lists and for Word as a table. **Contents** in the toolbar puts a **table of
contents**, a **list of figures** or a **list of tables** after the block of the caret,
filled with the pages as the document is typeset: a block of Typst markup too
(`#outline()`, `#outline(title: [List of Figures], target: figure.where(kind: image))`;
`title:` changes the title, which follows the document's language), written for LaTeX as
`\tableofcontents`, `\listoffigures` or `\listoftables` and for Word as a field Word
fills. A **page break** (Ctrl+Enter, or **Contents ▸ Page break**) makes the text after
the caret start a new page: it splits the paragraph the caret is in, or goes before a title
or a paragraph whose start the caret is at. On the screen a dashed line marked *Page
break* shows it (it is not printed); Backspace just after it, or Delete just before it,
takes it away. It is the Typst block `#pagebreak()`, `\clearpage` in LaTeX and a page
break in Word. The **index** lists the terms marked in the text in alphabetical order, with
the pages they are on (links to them), in two columns under a bold initial per letter. Select
words and click the tag button of the toolbar (Alt+Shift+X), then **Add to index**: the
words are the term, or type another one (*Waves, internal* for *internal waves*). With the
caret in an entry, the same button shows its term to change it or **Remove entry**; text
typed right after an entry is not part of it. **Contents ▸ Index** puts the index after the
block of the caret: the Typst block `#decker-index()` (`title: [Terms]` for another title),
`\printindex` of makeidx in LaTeX (each entry a `\index{term}`) and an `INDEX` field in Word
(each entry an `XE` field), which Word fills with its pages when its fields are updated. The
**Layout** tab holds the layout: one of
the built-in ones, or your own page size, margins, columns, font, headings and running
heads. The outline on the left lists the sections with their pages; a click goes there.
It also **reorganizes the document**: drag a section onto another to put it before that one
(or onto *At the end*), with its text, figures and subsections; the section of the caret
shows four buttons, ↑ and ↓ to move it past the section before or after it of its level,
← and → to make it a level higher or lower, its subsections with it (Alt+Shift+arrows do
the same from the text). Each is one step to undo.

**Changes are not lost**: while a document has changes not saved, decker keeps a copy of
its text every 20 seconds in the `recovery` folder of its settings (never in your file).
If decker stops before you save, opening the document again offers the changes back
(**Restore them**: an undo returns to the file as it was saved), and a document never saved
is offered when decker starts. Saving, or closing without saving, deletes the copy.

**Links**: select words and press **Link** (Ctrl+K), then type the address (`example.org`
is taken for `https://example.org`) and Enter. With the caret in a link, Ctrl+K shows its
text and address to change, **Remove link** to keep only the text, or **Open** to open it in
the browser; Ctrl+click on a link opens it too (web and mail addresses only).

**Comments**: select words and press **Comment** (Ctrl+Alt+M; without a selection, the word at
the caret), then type the comment in the **Comments** tab. The passage is highlighted on the
page; a click on a comment goes to it, and there it can be answered, edited, resolved
(hidden from the page and the list) or deleted. **Your name** at the top of the tab goes with
your comments and replies. Comments are not printed: they are kept in the title block of
`paper.md` (`[[comments]]`, each with its `quote`), and they find their passage by its words,
so edits elsewhere leave them in place. When the commented words themselves change, the
comment stays in the list, crossed out, without a place.

**Tracked changes**: the file button of the toolbar (Ctrl+Shift+E) turns tracking on, and the
status bar says *Tracking changes*. What you type is then underlined, what you delete struck
through instead of removed, in a colour of your name (**Your name** of the Comments tab); text
typed over a selection goes after the struck words, and deleting text you inserted takes it
away. Joining or splitting paragraphs, styles and blocks are not tracked. **Changes** in the
toolbar (with how many there are) selects the next or previous change, accepts or rejects the
one at the caret or in the selection (then goes to the next), or all of them. Struck words
are neither counted nor spell-checked. The page and the PDF show the changes; **File ▸ Export
PDF with the changes accepted** makes a clean copy, the document keeping them. The document
remembers that tracking is on (`track_changes = true`), and each change keeps its author and
date: `[warm]{deletion author="Ana" date=2026-12-01T10:00:00Z}[cold]{insertion …}`. Word
gets them as its own revisions (`w:ins`, `w:del`, with *Track Changes* on when it is on
here), LaTeX as `\added`, `\deleted` of the `changes` package (one colour per author; the
package's `final` option prints the text as accepted), pandoc as its `.insertion` and
`.deletion` spans, which its Word writer turns into revisions. The Word, LaTeX (`\added`,
`\deleted`, `\replaced`) and Markdown imports keep them.

**Spelling**: words the dictionary of the document's language does not know are underlined
in red, except the one being typed. A right click on one lists what could replace it, and
**Add to dictionary** (kept in your words, for every document) or **Ignore all** (until decker
closes). Formulas, raw Typst, `@` references, web addresses, words with digits and words in
capitals (acronyms) are not checked. decker brings English (US) and French dictionaries; it
also uses the Hunspell dictionaries of the computer (LibreOffice's, those of Linux
distributions), and **Add dictionary…** in the Document tab adds one (a `.dic` file and the
`.aff` beside it, as LibreOffice and Firefox use): the language with its region (`en-GB`,
`pt-BR`) picks the dictionary of that region when there is one. Your words and dictionaries
are in decker's settings folder (`words.txt`, `dictionaries/`); **Underline misspelled
words** turns the underlines off. The bundled dictionaries keep their licenses (SCOWL's for
English, the MPL 2.0 for French): see `crates/deck-spell/dictionaries`.

A new document is kept in a working folder until **Save as…** gives it a folder of its own:
its pictures are copied along.

## Leaving with your document

Nothing of a document is locked in decker. The file itself is Markdown you can read and edit
anywhere, and **File ▸ Export** writes:

- a **PDF**, in PDF/A when the layout asks for it (*PDF* in the Layout tab): the standard
  of archives, which universities ask theses in; or in PDF/UA, the accessible PDF public
  bodies ask for, which screen readers read out: each formula is read as it is typed (its
  source is its alternative text), each picture by its alternative text, which the export
  asks for when one has none, as it asks for a title. The PDF's metadata carries the
  document's title, authors and keywords;
- a **LaTeX project** (see [LaTeX export](#latex-export)): `main.tex` with the class of the
  layout, the formulas translated, the bibliography and the figures;
- a **Typst project**: `main.typ` and everything it reads (pictures, figures, bibliography,
  notations, fonts), which `typst compile main.typ` typesets exactly as decker shows it,
  and which you can go on writing in Typst;
- a **Word file** (see [Word export](#word-export)), to hand to someone who works in Word;
- a copy of the **Markdown** file;
- a **folder for pandoc** (see [Export for pandoc](#export-for-pandoc)), to reach HTML,
  EPUB, OpenDocument and the other formats of pandoc.

The same from the command line: `deck-convert paper-pdf`, `paper-latex`, `paper-typst`,
`paper-docx`, `paper-pandoc`.

## Coming from LaTeX

**File ▸ Import LaTeX…** reads a LaTeX document into a new document: choose its main
`.tex` file, then a folder for the document. The LaTeX files are left as they are. A report
lists what is to check, and **Preview with LaTeX…** shows the result typeset by LaTeX, to
compare with the original. From the command line:

```sh
deck-convert paper-import article.tex -o article/
```

`examples/latex-article/article.tex` is an article to try it on. What is read:

- **The text**: chapters and sections (starred ones are not numbered) with their labels,
  a document with `\chapter`s having chapters in its layout, paragraphs,
  bold and italic, underline (`\underline`, `\uline`, `\ul`), strikethrough (`\sout`,
  `\st`), `\textsuperscript`, `\textsubscript`, `\textsc` and `\hl` (soul's highlighting), lists inside lists, footnotes, accents (`\'e`, `\c{c}`), quotes and dashes,
  links (`\href`, `\url`), `\texorpdfstring` (the text, not the bookmark's), and the
  commands of journal templates that only set the page (`\onecolumngrid`, `\boldmath`…),
  pifont's check marks and crosses (`\ding{51}` is ✓, `\ding{55}` ✗), and the appendix
  package's `appendices` environment (what it holds is the appendix).
  The files the document reads with `\input` and `\include` are read in its place.
- **Formulas**, converted to Typst: `$…$`, `\(…\)`, `\[…\]`, `equation`, `align`, `gather`,
  `multline`, `eqnarray`, with their labels; `cases`, matrices and aligned lines inside. A
  formula that cannot be converted is shown as its LaTeX source and reported, with the
  reason when there is one (a name neither Typst nor the notations know): it is to write
  again. Habits of older sources are understood: unbraced arguments (`\mathcal R`,
  `\frac12`, `\hat S`), fonts of the text or of plain TeX inside a formula (`\textbf{y}`,
  `\bf{x}`, `{\cal R}` are `\mathbf{y}`, `\mathbf{x}`, `\mathcal{R}`), text with formulas
  inside (`\mbox{if $x>0$}`), `{n \choose k}` and `{a \over b}`, `\stackrel`, `\mathop{\rm
  sup}`, `\check`, `\breve` and the other accents, sized delimiters (`\big(`, `\Bigl\{`, left
  to Typst, which sizes its own), size switches, `\!` and `~`, and half-open intervals
  (`(0,1]`). The physics and braket packages' `\ket`, `\bra`, `\braket`, `\ketbra`,
  `\expval`, `\qty`, `\abs`, `\norm`, and `\nicefrac`, are converted too, unless the document
  defines a command of that name itself; so are bare font switches (`\rm cos`), `\phantom`,
  `\middle|`, quotes of the text in a formula, and `\varpropto`, `\mathds`, `\mathbbm`,
  `\dag`; `\xrightarrow{…}`, the physics package's `\comm` and `\acomm`, and siunitx's
  `\SI`, `\si` and `\unit` inside a formula (`\SI{3}{\meter\per\second}` is 3 m/s).
  `\mathopen`, `\mathrel` and their kin, `\thinspace` and the named spaces, `\color{…}`
  and `\mathchoice` (its first choice) are read as well.
- **Your commands**: a command used in formulas (`\newcommand{\Rey}{\mathit{Re}}`,
  `\newcommand{\pd}[2]{…}`) becomes a [notation](notations.md) of the document, and the
  formulas go on using its name (`Rey`, `pd(u, t)`): the LaTeX export writes it back as a
  command. A shorthand of the text (`\newcommand{\eg}{e.g.\ }`) is replaced by what it
  stands for. A command whose definition names what Typst does not know (`\vrule`, `\ht`)
  is kept as its LaTeX source, reported, to write again. Acronyms (`\newacronym`, `\DeclareAcronym`) are imported, and `\gls{dns}` or
  `\ac{dns}` is `@dns`.
- **Figures**: one figure per `\includegraphics`, with its caption, its label and its width;
  the picture is copied into `assets/` (looked for as LaTeX does, with `\graphicspath` and
  without its extension). Subfigures (subcaption's `subfigure`, `\subfloat`,
  `\subcaptionbox`, or pictures with captions of their own in one figure) become a figure of
  panels; a figure of several pictures under one caption becomes several figures.
- **Tables**: `tabular` (also `tabularx`, `longtable`) with its caption and label; cells that
  span columns or rows (`\multicolumn`, `\multirow`) are merged cells, rules are dropped.
- **References and citations**: `\ref`, `\eqref`, `\autoref`, `\cref` become `@label`, and
  the word before them goes (`Fig.~\ref{fig:tank}` is `@fig:tank`, which prints
  Figure 1); `\cite`, `\citep`, `\citet` and biblatex's commands become `@key`. The `.bib`
  file of `\bibliography` or `\addbibresource` is copied, with the citation style nearest to
  the BibTeX style. References written in the document (`thebibliography`) are kept as they
  are printed. A `.bib` file is kept as it is, but the entries Typst cannot read (a
  `year = {Oct. 2011}`, a month such as `October-November`) are mended for typesetting: the
  year keeps its number, a field that cannot be read is left out, and an entry that still
  cannot be read, or has no key (`@article{,`), is left out; the report says how many.
- **Tables of contents**: `\tableofcontents`, `\listoffigures` and `\listoftables` become
  decker's.
- **Page breaks**: `\newpage`, `\clearpage` and `\cleardoublepage` become page breaks
  (`\pagebreak`, a hint in a paragraph, is left out).
- **Tracked changes** of the `changes` package (`\added`, `\deleted`, `\replaced`), with
  the names `\definechangesauthor` gives.
- **The index**: `\index{term}` makes the word before it an entry (`sort@shown` gives the
  shown form, `term!sub` becomes *term, sub*), and `\printindex` the index.
- **The title block**: title, authors with their affiliations and addresses as `article`
  (with authblk), `jfm`, `elsarticle`, `revtex`, `llncs`, `IEEEtran` (`\IEEEauthorblockN`,
  `\IEEEauthorblockA`, the address on a line of its own being the author's) and EPL
  (`\inst` in `\institute`) write them, date, abstract, keywords.
- **The layout**: the class, the page, the margins and the fonts of the preamble (see
  [Layouts](#layouts)). A package of the document's own (a `.sty` file beside it, as arXiv's
  and conferences' templates are) gives its page too: its `geometry`, `\newgeometry` (also
  at `\AtBeginDocument`), the lengths of the page it sets (`\setlength\textwidth{16cm}`) and
  `\twocolumn`, plain TeX assignments as well (`\textwidth .84\paperwidth`, JHEP's style).
  So does a class of the document's own (a journal's `.cls` beside it): what
  the document's options declare (`\DeclareOption{doublecol}{\@twocolumntrue…}`), the
  class's defaults (`\ExecuteOptions`) unless an option of the document sets the same, and
  its lengths, reading in an `\if…\fi` only the branch its options choose; a length given
  as a register of the class (`\textwidth{\SFB@measure}`) is the length that register is
  set to. A class whose page is known here (A&A, MNRAS, ACM and the others of
  [Layouts](#layouts)) is not read: its known page is used. As in LaTeX, a length of the
  page set after `geometry` is loaded changes the page geometry gave. A length the
  class works out from others is left to it; a text size given without its margins is
  centred on the page. A journal's class is kept with its preamble for the LaTeX export; the
  `.cls`, `.bst` and `.sty` files beside the document are copied to the document's `latex`
  folder.

What the structure of a document does not describe is **kept as LaTeX**: a TikZ picture, a
listing, an environment the import does not know become a block that shows a note on the
page and that the LaTeX export writes as it was (the packages it needs are kept in the
layout's LaTeX preamble). A theorem, lemma, definition or proof of one paragraph becomes a
theorem block, longer ones paragraphs that start with their name; the sections after `\appendix` are the appendices. Commands the import does not know are left
out, their text kept, and listed in the report.

An article exported to LaTeX by decker is read back as it was: titles, text, labels,
notations, the bibliography.

## Coming from Word

**File ▸ Import Word…** reads a Word document (`.docx`) into a new document the same way:
choose the file, then a folder; the Word file is left as it is and a report lists what is
to check. From the command line, `deck-convert paper-import report.docx -o report/`. What
is read:

- **The text**: links (to web and mail addresses; those to places of the document are its
  cross-references); index entries (an `XE` field marks the word before it, and the `INDEX`
  field becomes the index); tracked changes, with their authors and dates; headings by their level (Word's *Heading 1*, *Heading 2*… or any style with
  an outline level), numbered when Word numbers them or when their number is typed
  (`2.1 Method`, the number then left to decker); a bold paragraph numbered like a section
  is taken for a heading too, and the report says so; paragraphs with bold, italic, underline, strikethrough, superscripts, subscripts,
  small capitals, highlighting (any colour, or a shaded run), colours and
  sizes; bulleted and numbered lists with their levels; footnotes, and endnotes (the
  layout's endnotes when the document has no footnotes);
  page breaks, those inside a paragraph and those of paragraphs set to start a page
  included. Text boxes are read as paragraphs where they are anchored.
- **Theorems**: a paragraph that starts with a bold *Theorem 2 (Stokes).*, *Lemma 3.*,
  *Definition 4.* (or *Théorème*, *Lemme*, *Définition*…) is a theorem of that kind and
  name, its italics left to decker; one that starts with an italic *Proof.* or
  *Démonstration.* is a proof, without its closing ∎. References to them come back as
  `@thm:…`.
- **Equations**: Word equations are converted to Typst, those of their own paragraph as
  displayed equations (numbered when a number `(1)` follows them, after a tab or in a table
  as Word users lay them out), the others inside the text. Superscripts and subscripts of
  the text keep their place.
- **Pictures** become figures, copied into `assets/` with their width on the page; the
  caption next to them (style *Caption*) is theirs, without its "Figure 1:", which decker
  writes (captions numbered "Figure 2.1" set the layout to number figures and tables by
  section). Tables keep their caption, their header row and their merged cells. A table that
  lays out pictures, each with its letter under it (*(a) Calm.*), followed by a caption is a
  figure of panels, as decker's Word export writes it.
- **Charts** (columns, bars, lines, areas, points and bubbles, pies and doughnuts, radar
  charts; stock charts as lines, 3-D charts flat) become figures drawn by Typst,
  `figures/chart1.typ`: their data, title, series names and axis titles are in the file,
  drawn with cetz-plot in decker's colors. Edit the numbers there to change the chart.
- **SmartArt** becomes a figure too, `figures/smartart1.typ`, with its text and structure:
  a cycle, a process (across, down, chevrons, bending), a hierarchy (an organization chart)
  or, for lists and the other layouts, a box for each item with its sub-items. The look of
  Word's layout is not copied.
- **Cross-references** (Word's *Insert ▸ Cross-reference*) become `@label`, and the word
  before them goes, as from LaTeX: "see Figure 2" is `see @fig:1`.
- **Citations of Zotero, Mendeley, EndNote and Word's own manager** become `@key`
  (`lovelace1843`), and their works `typst/references.bib`; the list of references these
  write at the end is left out, decker writes its own. A list of references typed as text (under *References*, *Bibliography*…)
  becomes entries that keep their printed text, and `[1]`, `[2, 3]` or `[4–6]` in the text
  cite them; in a list by authors and years, `(Smith, 2020; Jones et al., 2021a)` does, with
  an author–year style. pandoc's list (*Bibliography* style) is read the same way. The report counts the entries not cited this way (Typst prints only
  the works cited): cite them with `@key`.
- **The title block**: the title (style *Title*, else the file's properties), the authors,
  affiliations and date as decker's Word export writes them, the abstract (a section or a
  paragraph *Abstract*) and the keywords (*Keywords:*, *Index Terms—*).
- **The layout**: the page, the margins, the columns, the font, its size and the language;
  chapters when the *Heading 1* style starts a page.
- **A table of contents**, a list of figures or of tables Word made becomes decker's, under
  its title.
- **Comments** become decker's, on the same words, with their author, date, replies and
  whether they are resolved. A comment whose words are not in decker's text (on an
  equation, in a text box) is kept without a place, and the report says how many.

Not read, and reported: surface charts (paste them as
pictures), EMF and WMF pictures (kept, but to replace by PNG or SVG). A document
exported to Word by decker comes back with its title block, sections, labels, equations,
figures and tables.

## Coming from Markdown

**File ▸ Import Markdown…** reads a document written for pandoc (`.md`) into a new
document, as the LaTeX and Word imports do; from the command line,
`deck-convert paper-import notes.md -o notes/`. What is read:

- **The metadata** between `---` lines: the title, the authors (names, or maps with
  `name`, `email`, `corresponding` and `affiliation`, one or a list), the date, the abstract, keywords, the language, `bibliography`, and pandoc-crossref's
  `numbersections`, `figPrefix`, `tblPrefix`, `tblLabels` and `chapters` (numbering within sections),
  and a `documentclass` with chapters (`report`, `book`, `memoir`…) for chapters;
  the page from pandoc's LaTeX variables (`papersize`, `fontsize`, `geometry`,
  `classoption`, `linestretch`, `mainfont`, `indent`) and the LaTeX of `header-includes`
  (a watermark, list labels…), read as the preamble pandoc writes for them.
- **The blocks**: headings (`#` and underlined), paragraphs, lists, quotes, code blocks,
  pipe tables with their caption (`Table: …` or `: …`), pictures alone in their paragraph
  as figures (`![caption](tank.png){#fig:tank width=60%}`), and figures of several pictures
  in a `:::` div; equations between `$$` with a label `{#eq:energy}`; theorem, lemma,
  definition and proof divs (`::: {#thm:stokes .theorem}`).
- **The text**: emphasis, strikethrough, `~sub~` and `^super^`, footnotes (`^[…]` and
  `[^1]`), links, `[text]{.underline}`, `{.smallcaps}` and `{.mark}` (highlighted), inline code and `$…$` formulas;
  citations (`[@key, p. 3]`, `@key`) and pandoc-crossref's references (`@fig:tank`,
  `@tbl:…`, `@sec:…`, `@eq:…`).
- **Raw blocks**: `\newcommand` lines become notations; a ```` ```{=typst} ```` block is
  kept as Typst; other raw LaTeX is read as LaTeX.

A document exported for pandoc by decker comes back as it was.

## Coming from Typst

**File ▸ Import Typst…** reads a Typst document (its main `.typ` file) into a new document;
from the command line, `deck-convert paper-import thesis.typ -o thesis/`. Formulas are
already Typst, so they come as they are. What is read:

- **The structure**: headings (`=`, and `#heading(level: 2, numbering: none)[…]`) with
  their labels, paragraphs (`#align(center)[…]` for a centred one), bulleted and numbered
  lists with their levels, `/ Term: description` items as paragraphs, equations between
  `$ … $` (numbered when the document sets `math.equation(numbering: …)`), code blocks,
  `#quote(block: true)[…]`, theorems written as `#theorem[…]`, `#lemma(title: […])[…]`,
  `#proof[…]` (as the packages of theorems name them), `#pagebreak()` and `#outline()`.
- **Figures**: `#figure(image("tank.png", width: 80%), caption: […]) <fig:tank>`, the
  picture copied to `assets/`; a figure of a `table(…)` is a table (its `table.header`, its
  columns and their alignment), one of code a listing.
- **The text**: `*strong*`, `_emphasis_`, `#underline`, `#strike`, `#smallcaps`, `#highlight`,
  `#super`, `#sub`, `#text(…)` with its weight, style, size, `fill` and font, inline formulas and code, links, footnotes, references `@fig:tank`
  (with their supplement `@fig:tank[Fig.]`) and citations (`@key`, `#cite(<key>,
  supplement: [p. 3])`), with `#bibliography("refs.bib", style: "apa")` for the
  bibliography and its style.
- **The title block**: the arguments of `#show: template.with(title: …, authors: …,
  abstract: …, keywords: …, date: …)` and of `#set document(…)`. A Typst project that
  decker exported comes back whole: its title block with the authors' affiliations and the
  corresponding author's email, and its blocks as they were.
- **The layout**: the `set` and `show` rules of the document and of the template it
  imports, read as a [Typst template](#layouts) is, and the language of `set text(lang: …)`.
- **The files it `#include`s** are read in their place: a thesis of one file per
  chapter comes as one document.

What the structure does not describe (a `#grid`, a `#rect`, a function of your own) is kept
as a **block of Typst**, typeset as it is; the document's `#let` definitions are kept at its
top, so those blocks and the formulas still find them.

## A document is a folder

```text
report/
  paper.md          the text
  assets/           pictures
  figures/          drawings made with decker (.fig.json) and Typst figures (.typ)
  typst/            the bibliography (.bib) and Typst modules
  fonts/            optional: .ttf and .otf files usable by name
  latex/            optional: what LaTeX needs beside main.tex (a journal's class, its .bst)
  notations.toml    optional: notations and acronyms, as in a deck
```

`examples/report` in the repository is a small one to try:

```sh
deck-convert paper-pdf examples/report -o report.pdf
deck-convert paper-latex examples/report -o report-latex
deck-convert paper-typst examples/report -o report-typst
deck-convert paper-docx examples/report -o report.docx
```

Without `-o`, the PDF is written next to the folder under its name (`report.pdf`) and the
LaTeX project into `report-latex/`. The PDF needs a `deck-convert` built with Typst (see
[The converter command line](converter.md)).

## The text: `paper.md`

The file is readable and made to be compared between versions: one paragraph is one line. It
looks like Markdown, but it is decker's own format, with maths in **Typst** syntax, so other
Markdown tools will not render its formulas.

```markdown
+++
title = "Waves in a tank"
date = "May 2026"
language = "en"
keywords = ["surface waves", "dispersion"]
affiliations = ["Department of Waves, University of Somewhere"]
abstract = "We measure how fast waves travel in a tank."

[[authors]]
name = "Ada Lovelace"
affiliations = [0]
email = "ada@example.org"
corresponding = true
+++

# Introduction {#sec:intro}

In shallow water the speed is $c = sqrt(g h)$. **Long waves** feel the bottom *first*.

- a wavemaker at one end;
- probes every metre.

$$ omega^2 = g k tanh(k h) $$ {#eq:dispersion}

![The tank.](assets/tank.png){#fig:tank width=60%}

| Depth (cm) | Speed (m/s) |
|------------|-------------|
| 2          | 0.44        |
Table: Measured speeds. {#tab:speeds}

See @eq:dispersion, @fig:tank and @tab:speeds, as in @sec:intro.
```

### The title block

The file starts with a title block in TOML between two `+++` lines. Every key is optional.

| Key | Holds |
|---|---|
| `title`, `date` | The title; the date as it is printed |
| `language` | The language of the text (`en`, `fr`…): hyphenation, and the language of the notations |
| `keywords`, `affiliations` | Lists of texts |
| `abstract` | The abstract: text as in a paragraph (inline maths, citations) |
| `math_preamble` | The Typst definitions: your own `#let`s, which formulas and Typst blocks use, and whose functions of one argument are [paragraph styles](#the-editor) |
| `[[authors]]` | One per author: `name`, `affiliations` (positions in the list above, counted from 0), `email`, `corresponding` |
| `[layout]` | The [layout](#layouts), only where it differs from the default one |
| `[bibliography]` | `file` (a file of `typst/`, such as `refs.bib`) and `style` (`ieee` by default; the [styles of a deck](citations.md#style)) |
| `[notations]` | How the document uses `notations.toml`: `language`, `tags` (see [Notations and acronyms](notations.md)) |
| `[[comments]]` | One per comment: `quote` (the words commented on), `occurrence` (which time they occur, from 0, when not the first), `text`, `author`, `date` (ISO 8601), `resolved`, and `[[comments.replies]]` with `text`, `author`, `date` |

### Blocks

Blocks are separated by an empty line:

| Block | Written as |
|---|---|
| Heading | `# Title`, `## Title`…; `{-}` after the title for no number, `{#sec:name}` for a label, `{- #sec:name}` for both; `{.appendix}` on the section where the appendices start |
| Paragraph | one line of text; a line `{align=center}` (or `right`, `justify`) before it for another alignment |
| List item | `- text` or `1. text`, two spaces deeper per level; a numbered list starts at the number of its first item (`4. text`), and an item whose number is neither the next nor 1 starts it again there |
| Equation | `$$ source $$ {#eq:name}`; several lines between two `$$` lines; `{-}` for no number |
| Figure | `![caption](file){#fig:name width=60%}`; the width is a share of the text width; `fig-alt="…"` its alternative text; `landscape` for a page turned sideways (tables too); `trim="l b r t"` the points cut off its edges |
| Figure of panels | `::: {.subfigures #fig:name width=90%}`, a line `![caption](file){#fig:panel}` per panel, an empty line, the caption, then `:::` (as pandoc-crossref reads subfigures) |
| Table | rows written with `\|`, a row of dashes under the header row (`:-:` a centred column, `--:` a right one), then `Table: caption {#tab:name}` on the next line (`{align=lcr}` there for a table without a header); merged cells as ranges there, `{#tab:name span=B1:C1,A2:A3}`, and the widths of the columns, `widths=30%,auto` |
| Theorem | `::: {.theorem #thm:name name="Stokes"}`, its text on the next line, then `:::` (`.lemma`, `.definition`, `.proof`…) |
| Quotation | `> text`; consecutive `>` lines are one quotation |
| Paragraph of a style | `::: {custom-style="note"}`, the text, then `:::` |
| Listing | a fenced block of its language (` ```python `; ` ```text ` for plain text, ` ```{.latex} ` for a listing of LaTeX or Typst), then `Listing: caption {#lst:name}` on the next line |
| Raw Typst | a fenced block ` ```typst `, optionally followed by a ` ```latex ` block: what the LaTeX export writes in its place |

Reading is forgiving of what a hand leaves in a file: a paragraph wrapped over several lines is
one paragraph, `*` and `+` also start list items, lists may be indented by four spaces, and a
file without a title block is read as text alone. Only a title block that is not TOML, or not
closed, is an error.

### In the text

- `**bold**` and `*italic*`; `[text]{color=#FF0000 size=14 font="Fira Sans"}` for other
  styles, and `[text]{underline}`, `{strike}`, `{sup}`, `{sub}`, `{smallcaps}` and pandoc's
  `{.mark}` for highlighted text (several go together: `[CO]{smallcaps underline}`). They
  are `#underline`, `#strike`, `#super`, `#sub`, `#smallcaps` and `#highlight` in Typst;
  `\uline` and `\sout` (with ulem), `\textsuperscript`, `\textsubscript`, `\textsc` and
  soul's `\hl` in LaTeX; Word's own run styles in Word (yellow highlighting there).
- `[cold]{insertion author="Ana" date=…}` and `[warm]{deletion …}` are tracked changes.
- `[internal waves]{index}` is an entry of the index under its own words,
  `[tanks]{index="Tanks, stratified"}` under the term given.
- `[soliton]{custom-style="term"}` is in the character style `term` of the Typst
  definitions.
- `$…$` is inline maths in Typst syntax.
- `@name` refers to a labelled block (it prints Section 1, Figure 2, Table 3 or Equation 1),
  cites a key of the bibliography, or prints an acronym of the notations, as on slides. The
  references are listed at the end of the document when it cites.
- Brackets right after the name, as in Typst, add to it: `@smith2020[p. 12]` cites page 12
  (*[1, p. 12]*; `\cite[p.~12]{smith2020}` in LaTeX, `[@smith2020, p. 12]` for pandoc, the
  locator of the Zotero field in Word, read back by the imports); `@fig:tank[Fig.]` calls the
  figure *Fig. 2* in that place, and `@fig:tank[]` prints its number alone (*Figures 2 and 3*
  as `Figures @fig:a[] and @fig:b[]`). `@fig:tank[page]` prints the page the figure is on,
  *page 7* (in the document's language), for a reference far from its block: Typst's
  `ref(form: "page")`, `page~\pageref{fig:tank}` in LaTeX, a `PAGEREF` field in Word (which
  Word fills in when it opens the file, asking first). pandoc has no pages: its export refers
  to the figure instead, and says so. The imports read each back.
- A numbered list may start at another number than 1, or start again further on: **Number
  from** in the Block tab of an item (empty: it follows the item before). Typst writes
  `enum.item(4)`, LaTeX sets the counter (`\setcounter{enumi}{3}`), Word gives the list a
  numbering of its own starting there, pandoc starts the list at its first number. They come
  back from each: Typst's `4.`, `enum(start: …)` and `enum.item(…)`, LaTeX's counters and
  enumitem's `start=`, Word's starts and overrides.
- `^[A remark, with $x$ or @eq:one if needed.]` is a footnote: its number in the line, its
  text at the foot of the page (`\footnote{…}` in LaTeX). It stays within one style: making
  part of it bold cuts it. With **Endnotes instead of footnotes** (the Layout tab,
  `endnotes = true`), as some journals and the humanities have them, the notes are numbered
  in the text and printed together under *Notes* (in the document's language) after the
  text, before the references, each number a link to its note and back: the endnotes
  package's `\endnote` and `\theendnotes` in LaTeX, Word's own endnotes. LaTeX's
  `\endnote`s and a Word document's endnotes come back so; pandoc has no endnotes, and its
  writers place the notes.
- `[the guide](https://example.org/guide)` is a link: its text, going to the address. An
  address written as it is (`https://example.org`, `www.example.org`) is a link too, without
  the full stop after it; `mailto:` and `doi:` addresses are linked between brackets. Links
  are printed in blue; with the caret in one, its address shows.
- A backslash makes the next character plain: `\*`, `\$`, or `\#` at the start of a line.
- Two dollar signs in a paragraph would hold a formula between them: write a price as
  `$dollar$5` (the import from LaTeX does it for `\$`).

### Figures

A figure is a file of the folder: a picture (PNG, JPEG, PDF, SVG), a Typst source
(`figures/plot.typ`) or a **drawing** made with decker's shapes (`figures/tank.fig.json`).

**Drawing**, in the toolbar, adds a figure with a new drawing (`figures/drawing-1.fig.json`)
and opens it with the tools of the slides: shapes, arrows, text boxes, formulas, tables,
pictures, Typst figures, with the same keys, alignment guides and undo. **Back to the
document** saves the drawing and shows the page again, the figure selected; **Discard
changes** goes back without saving what was changed since the last save (Ctrl+S saves
without leaving). A drawing is opened again by a double click on it, or by **Edit drawing…**
in the figure's panel. The **Drawing** tab of the panel holds the size of the canvas; what
belongs to a presentation only (slides, layouts, animations, notes, videos) is not offered.
A presentation open in the same window is put aside while the drawing is edited; with
unsaved changes it has to be saved first.

A drawing holds what a slide holds on a canvas of its own size, in points:

```json
{
  "version": 1,
  "width": 360.0,
  "height": 150.0,
  "elements": [
    { "type": "shape", "rect": { "x": 40, "y": 30, "w": 280, "h": 90 }, "kind": "rectangle",
      "stroke": { "color": "#222222", "width": 1.5 } },
    { "type": "math", "rect": { "x": 156, "y": 80, "w": 20, "h": 20 }, "source": "h" }
  ]
}
```

**Panels.** **Add a panel…**, in a figure's panel on the right, puts another picture beside
the first: the figure is then made of panels, side by side (four to a row) and lettered (a),
(b)… under their pictures, with one caption for the whole under them. The caption of each
panel is typed on the page under its letter, like a figure's; each takes a label of its own
(`fig:calm`), and `@fig:calm` prints *Figure 1a*. Panels are moved left and right,
replaced and removed in the figure's panel; a figure left with one picture is a plain
figure again. The LaTeX export writes them as `subfigure`s of the subcaption package, the
Word export as a table without borders with the letters under the pictures, the export for
pandoc as pandoc-crossref's subfigures.

**Landscape pages.** *On a landscape page*, in the panel of a figure or a table, puts it on a
page of its own turned sideways, for a table too wide for the page upright: the text goes on
on the next page, upright. The LaTeX export writes the `landscape` environment of pdflscape
around it (PDF viewers show the page turned), the Word export a section of its own with
landscape pages; the export for pandoc, which has none, says it keeps them upright. It is
written `landscape` among the attributes in `paper.md` (`{#tab:wide landscape}`), and comes
back from LaTeX (`landscape`, rotating's `sidewaystable` and `sidewaysfigure`), Word (a
landscape section in an upright document) and Typst (`#page(flipped: true)[…]`).

**Across the columns.** In a two-column layout, *Across the columns*, in the panel of a
figure or a table, sets it across both columns at the top of the page, as journals place
wide figures: `place(top, float: true, scope: "parent")` in Typst, `figure*` and `table*` in
LaTeX, a section of one column, continuous, in Word (which keeps it where it is in the text,
the columns above balanced). It is written `wide` among the attributes in `paper.md`
(`{#fig:field wide}`) and comes back from LaTeX's starred floats, Word (a section of one
column in a document of two) and Typst (`scope: "parent"` on a figure or a `place` around it).
The export for pandoc writes it as the others, and says so.

**Long tables.** A table of more than 30 rows goes on over the pages instead of being
pushed whole to the next one: the PDF breaks it between rows, its header row repeated at the
top of each page; a shorter table moves whole to the next page when it does not fit. The
LaTeX export writes such a table, in a one-column layout, as a `longtable` (the longtable
package), its caption kept; shorter tables stay floats.
The Word export marks the header row as one to repeat on each page. A `longtable` read from
LaTeX comes back as one table: the head written again for the following pages and the feet
are left out.

**Alternative text.** What a picture shows, for readers who cannot see it, is typed in the
figure's panel (*Alternative text*): screen readers read it out. It is the picture's `alt` in
Typst (and so in the tagged PDF), `alt={…}` of `\includegraphics` in LaTeX (a key LaTeX knows
since 2023; the export makes it known to older ones, which ignore it), the description of the
picture in Word, and `fig-alt` for pandoc; it is written `fig-alt="…"` in `paper.md`. It comes
back from each (Word's description unless it is only the name of the picture's file).

**Cropping.** A picture's margins of white, or a part of it not wanted, are cut off in the
figure's panel (*Crop*): four lengths in points (72 an inch) off its left, bottom, right and
top edges, as LaTeX's `trim` gives them; the part left is shown at the figure's width. It is
`trim=… ,clip` of `\includegraphics` in LaTeX (read on import, in any unit, and written
back), Word's crop of the picture (both ways; a raster picture is measured at 72 pixels an
inch) and `trim="l b r t"` in `paper.md`. A figure of panels is not cropped.

The elements are those of a slide (see [The deck format](format.md)). The drawing is drawn
by the renderer of the slides: its text is in the document's font and size unless it sets
its own, its formulas use the document's notations, and it stays vector in the PDF. Without
a width, the figure has the size of the canvas (a point of the drawing is a point of the
page); with one, it is scaled to that share of the text width. `examples/report` has one.
Drawings are exported with the document: as a PDF for LaTeX, a picture for Word, an SVG
for the Typst project.

## Layouts

A layout is the look of a document: page, margins, columns, fonts, sizes, line and paragraph
spacing, heading numbers and sizes, running header and footer. Nine are built in:

```sh
deck-convert paper-layout
```

lists them: `A4 article` (the default), `US Letter article`, `Two-column article`,
`Technical report`, and the journals' `JFM`, `Elsevier article`, `IEEE journal`,
`APS (REVTeX)` and `Springer LNCS`, whose page is approximate and whose LaTeX export uses the
publisher's class.

Layouts travel **to and from LaTeX, Typst and Word**, for technical reports as well as journals:

```sh
# Use a built-in layout in a document
deck-convert paper-layout "Technical report" --into report/

# Read the layout of a LaTeX document or template (its class and preamble)
deck-convert paper-layout thesis.tex --into report/

# Read the layout of a Typst template
deck-convert paper-layout template.typ --into report/

# Read the layout of a Word template or document (an institution's .dotx)
deck-convert paper-layout house.dotx --into report/

# Write a document's layout as a LaTeX preamble, or as a Typst template
deck-convert paper-layout report/ -o layout.tex
deck-convert paper-layout report/ -o template.typ

# …or as a Word template, whose styles are the layout's
deck-convert paper-layout report/ -o house.dotx
```

In the app, **From a file…** beside the layout's name in the Layout tab takes the layout of
any of these files (one edit, undone at once).

`--into` replaces the `[layout]` of the document's `paper.md`. What a format cannot say is
listed as notes when reading. From LaTeX, decker reads the class and its options, `geometry`,
the usual lengths, line spacing (`setspace`, `\linespread`), font packages, heading
definitions (`titlesec`, KOMA, memoir), whether pages are numbered, and the headers and
footers set with `fancyhdr` (`\fancyhead`, `\fancyfoot`, `\lhead`…: those of the odd pages,
with `\thepage`, `\leftmark` and `\pageref{LastPage}` read as `{page}`, `{section}` and
`{pages}`); from Typst, the `set` and `show` rules of the template (page,
text, par, heading, columns), a rule that starts a page before each level 1 heading being
read as chapters; from Word, what its import reads of the page, the styles (Normal's font,
size and spacing, the headings'), the sections' columns, heads and feet, and the settings
(two-sided, hyphenation, footnote numerals), the headings' numbering being that of the
*Heading 1* style when there is no heading yet. A layout read so is named after its file.
The Word export writes a template (`.dotx`) when the file it is given is named so.

**A journal's or an institution's class** (anything but `article`, `report`, `book`, KOMA or
memoir) is kept as it is: the layout remembers the class, its options and the preamble, and the
LaTeX export uses them untouched, without overriding the page or the fonts. On screen, the
look is only approximated. The LaTeX of one of decker's own journal layouts (JFM…), named so
in its first line, comes back as that layout, page, headings and running head included, with
the line numbers and the names and numbering of figures and tables it says.

A written Typst template (`-o template.typ`) is usable outside decker:

```typst
#import "template.typ": template
#show: template.with(title: [A title], authors: ("A. Author",), abstract: [Text.])
```

### Typesetting with your own Typst template

A Typst template can also typeset the document **as it is**, instead of being read into a
layout: **Layout ▸ Typst template ▸ Add…** copies a `.typ` file (and the Typst files beside
it, which it may import) into the document's `typst/` folder and applies it; the list picks
another template of that folder, or none. In `paper.md` it is `typst_template =
"journal.typ"` under `[layout]`.

The template defines a function `template` that wraps the document, as the written ones do.
decker calls it with the title block, each argument only if the function takes it:

```typst
#show: template.with(
  title: [Waves in a tank],
  authors: ((name: "Ada Lovelace", affiliations: (1,), email: "ada@example.org",
             corresponding: true),),
  affiliations: ([Department of Waves],),
  abstract: [We measure…],
  keywords: ("waves", "tanks"),
  date: [May 2026],
)
```

The page view, the PDF and the Typst project use the template; the text is still typed on the
page. Equations are numbered `(1)` unless the template sets otherwise. A template of another
shape (other argument names) needs a few lines that call it: write them in a `.typ` file of
the folder and apply that file. When the template does not compile, the layout's settings
typeset the document and the Layout tab shows the error. The LaTeX and Word exports keep
using the layout's settings, which the template does not change.

### The layout in `paper.md`

`[layout]` holds only the settings that differ from the default layout (A4, 25 mm margins,
11 pt, one column). Lengths are in points (1/72 inch).

```toml
[layout]
name = "My report"
columns = 2
size = 10.0

[layout.margins]
top = 50.0

[layout.header]
left = "{title}"
right = "{section}"

[layout.footer]
center = "{page} / {pages}"
```

| Key | Sets |
|---|---|
| `name` | The layout's name |
| `width`, `height`, `[layout.margins]` (`top`, `bottom`, `left`, `right`) | The page and its margins |
| `columns`, `gutter` | One or two columns, and the gap between them (**Gap** in the Layout tab, with two columns or more) |
| `font`, `font_fallback`, `size` | The text font, the fonts tried when it is missing, the text size |
| `leading`, `par_spacing` | The space between lines and between paragraphs, as multiples of the text size (**Leading** and **Spacing** in the Layout tab; an empty spacing is the usual one) |
| `justify`, `indent` | Justified text; the indent of a paragraph's first line (0: paragraphs are spaced instead) |
| `heading_numbers`, `heading_numbering` | Whether headings are numbered, and how: `1.1`, `1.1.` (a dot after the number), `I.A.1`, `A.1`, `1.a` (the **Numbering** of the Layout tab's headings). The LaTeX export redefines `\thesection` and the rest (`\Roman{section}`…) and, for the dot, `\@seccntformat` (`\autodot` in KOMA-Script, `\setsecnumformat` in memoir); the Word export gives each level its numerals. Both imports read the numbering back, LaTeX's from the counters a preamble redefines |
| `list_numbering` | How numbered lists are numbered, level by level, as a Typst numbering pattern: `1.` (every level, the default), `1.a.i.`, `1)a)i)`, `(1)(a)(i)` (**Numbered lists** in the Layout tab). `set enum(numbering: …)` in Typst, `\labelenumi` and the rest in LaTeX (written too for lists inside lists numbered `1.`, which LaTeX would number (a)), each level's numerals in Word, pandoc's fancy list markers (`(a)`, `i.`, `1)`); read back from Typst, LaTeX and Word |
| `hyphenate` | Words are cut at the end of lines of justified text, as Typst does (true by default; **Hyphenated** in the Layout tab). When false: `set text(hyphenate: false)` in Typst, `\usepackage[none]{hyphenat}` in LaTeX (and for pandoc, in `header-includes`); Word hyphenates justified text when true (`autoHyphenation`). Read back from Typst, LaTeX and Word (a Word document hyphenates only when it says so) |
| `footnote_numbering` | How footnotes are numbered: `1` (the default), `*` (*, †, ‡…), `a`, `A`, `i`, `I` (**Footnotes** in the Layout tab). `set footnote(numbering: …)` in Typst, `\thefootnote` in LaTeX (whose `\fnsymbol` has nine marks and letters 26: the export warns of more notes), Word's numerals for footnotes; read back from Typst, LaTeX and Word. For pandoc it is LaTeX in `header-includes`, which its other formats leave out, as the export says |
| `heading_font`, `heading_sizes`, `heading_bold`, `heading_above`, `heading_below` | The headings: font, sizes of levels 1 to 3, weight, space above and below (the first three in the Layout tab) |
| `page_numbers` | Page numbers at the foot |
| `line_numbers` | Every line numbered in the margin, as journals ask of a manuscript sent for review (the **Line numbers** box of the Layout tab). The LaTeX export loads `lineno` and the Word export turns on Word's line numbering; both imports read it back |
| `[layout.header]`, `[layout.footer]` (`left`, `center`, `right`) | The running header (every page but the first) and footer. `{title}`, `{authors}`, `{section}`, `{page}` and `{pages}` are filled in. A footer replaces the page number: write `{page}` in it |
| `table_caption_above` | A table's caption above it (a figure's is always below): **Table captions above the tables** in the Layout tab |
| `figure_name`, `table_name` | What captions and references call figures and tables, as a journal asks (`"Fig."` prints *Fig. 1*); empty for the word of the document's language. The **Figures and tables** part of the Layout tab sets them; they are Typst's `supplement`, LaTeX's `\figurename` and `\tablename`, Word's captions and references, pandoc-crossref's `figPrefix` and `tblPrefix`, and come back from Typst templates and LaTeX preambles |
| `table_grid` | Tables ruled round every cell, as many reports and forms have them, rather than with rules above, below and under the header only (booktabs' rules): a `stroke` in Typst, rules between the columns and `\hline` (`\cline` round cells merged down) in LaTeX, borders inside and out in Word. Read back from a Typst table with a stroke, a LaTeX tabular with `\|` in its columns, a Word table with inside borders or the *Table Grid* style. **Tables ruled round every cell** in the Layout tab |
| `roman_tables` | Tables numbered I, II, III… (as IEEE journals do): `\Roman{table}` in LaTeX, a `ROMAN` field in Word, `tblLabels: Roman` for pandoc-crossref |
| `equations_by_section` | Equations numbered (2.1), (2.2)… within level 1 sections, (A.1) in the appendices: `\counterwithin{equation}{section}` in LaTeX (read back from a preamble, as `\numberwithin` is), the number as text in Word. **Equations numbered by section** in the Layout tab |
| `equation_numbers_left` | Equation numbers at the left of the column, as some journals and fields have them: `number-align: left` in Typst, the `leqno` class option in LaTeX, the number's cell before the formula in Word; read back from all three. Pandoc's writers put them where they do, and the export says so. **Equation numbers on the left** in the Layout tab |
| `figures_by_section` | Figures and tables numbered 2.1, 2.2… within level 1 sections (panels 2.1a, tables 2.I when they are Roman), as theses and reports number them: `\counterwithin{figure}{section}` in LaTeX, the number as text in Word captions and references, `chapters: true` for pandoc-crossref (which then numbers equations so too, and the export says so when they are not). **Figures and tables numbered by section** in the Layout tab |
| `chapters` | Level 1 headings are chapters, as theses, reports and books have them: each starts a page, under *Chapter 1* (*Chapitre 1* in French…), and references to one say *Chapter 1*. Equations, figures and tables numbered by section are numbered by chapter. `\chapter` in LaTeX, with the `report` class for an article (a journal class without chapters keeps sections, with a warning); the *Heading 1* style starts a page in Word, numbered *Chapter 1*; `documentclass: report` for pandoc. **Level 1 headings are chapters** in the Layout tab |
| `pdf_standard` | The standard the exported PDF conforms to, as Typst names them: `a-2b` or `a-3b` for PDF/A, which archives and universities ask theses in, `ua-1` for PDF/UA, the accessible PDF (the **Standard** of the Layout tab's *PDF*); the export says what stands in the way, if anything does. Without `ua-1`, a PDF whose tags of accessibility Typst fails to write is written without them, rather than not at all |
| `roman_front_matter` | The pages before the main matter are numbered i, ii, iii…, and the main matter, from the first numbered level 1 heading, 1, 2, 3… on a page of its own: `numbering: "i"` then `counter(page).update(1)` in Typst (read back from a template), `\pagenumbering` in LaTeX, a section numbered in lower roman numerals in Word. **Front matter numbered i, ii, iii** in the Layout tab |
| `endnotes` | The notes are endnotes, printed under *Notes* after the text: **Endnotes instead of footnotes** in the Layout tab |
| `two_sided` | Printed on both sides and bound: the left and right margins become the inner and outer ones, swapping on left-hand pages; the running head and foot are mirrored there (left and right swapped); chapters start on a right-hand page. `inside`/`outside` margins in Typst, `twoside` (with `openright` for chapters) and `inner`/`outer` geometry in LaTeX, mirrored margins and even-page headers in Word; read back from all three. **Two-sided, for binding** in the Layout tab |
| `title_page` | The title, the authors, their affiliations and the date alone on the first page, centred, without a running head or a number; the abstract and the text start on the next page, page 1, as theses and reports have it. A page of its own in Typst, the `titlepage` class option in LaTeX (`notitlepage` for `report` and `book`, which have one by default, so a report read without it has one), a section centred on its page in Word (LibreOffice 24 sets it at the top of its page); read back from all three. **Title on a page of its own** in the Layout tab |
| `watermark` | A word printed faintly across every page, the title page too (`DRAFT`, `CONFIDENTIAL`): the page's `background` in Typst, the draftwatermark package in LaTeX, Word's own watermark (WordArt in the header); read back from all three. For pandoc it is LaTeX in `header-includes`, which its other formats leave out, as the export says. **Watermark** in the Layout tab |
| `[layout.latex_class]` (`name`, `options`, `preamble`) | The LaTeX class the layout stands for |

Fonts are the ones bundled with decker (see [Text](text.md#fonts)) and those of the
document's `fonts/` folder; a font that is not there falls back on the next of
`font_fallback`.

## Export for pandoc

decker's own `paper.md` writes formulas in Typst, which other Markdown tools do not read.
**File ▸ Export for pandoc…** (or `deck-convert paper-pandoc report/ -o report-pandoc/`)
writes a folder of standard [pandoc](https://pandoc.org) Markdown instead:

- `paper.md`: the title block as YAML metadata (title, authors with their affiliations,
  date, abstract, keywords, language), the text with **LaTeX formulas** (`$…$`, display
  equations as `$$…$$`), footnotes as `^[…]`, `@key` citations, and the notations defined
  as `\newcommand`s in the formulas' preamble;
- labels in the syntax of [pandoc-crossref](https://github.com/lierdakil/pandoc-crossref):
  `{#sec:…}`, `{#eq:…}`, `{#fig:…}`, `{#tab:…}`, with references as `@fig:wave`;
- the pictures, and the drawings and Typst figures drawn as SVG; a figure of panels is a
  div of pictures followed by its caption, as pandoc-crossref reads subfigures;
- the bibliography, named in the metadata for `--citeproc`, with the CSL file of the citation
  style when it is one of the document's (`csl:`; the import reads it back);
- **the page** as the variables of pandoc's LaTeX template: `papersize`, `fontsize`,
  `geometry` (the margins, and `inner`/`outer` when two-sided), `classoption`
  (`twoside`, `twocolumn`, `leqno`, `titlepage`…), `linestretch`, `mainfont` and `indent`,
  with the watermark and the numbering of headings and lists as raw LaTeX in
  `header-includes`; `pandoc -s -o paper.pdf` prints the pages decker does. A journal's
  class has its own page, and none of these are written for it.

Acronyms are written long (short) the first time and short after; character styles become
`**bold**`, `*italic*`, `~~struck~~`, `^super^`, `~sub~`, `[underlined]{.underline}` and
`[small capitals]{.smallcaps}` and `[highlighted]{.mark}`; a page break is a raw LaTeX `\newpage`, and raw LaTeX or Typst
blocks are kept as raw blocks of their format. Pandoc has no index: the index and its
entries are left out, with a warning. A Markdown table has no merged cells: the
text of a merge is in its first cell, the others empty, and a warning says so. Then, for instance:

```bash
pandoc paper.md --filter pandoc-crossref --citeproc --mathjax -s -o paper.html
```

Without pandoc-crossref, references to sections, equations, figures and tables are left
as unresolved citations.

## Word export

**File ▸ Export Word…** (or `deck-convert paper-docx report/ -o report.docx`) writes a
`.docx` file made to be worked on in Word, not a picture of the pages:

- **styles**: the title, authors, affiliations, abstract, headings, captions, table text
  and references each have their Word style, set from the layout (fonts, sizes, spaces,
  page, margins, columns, running heads and feet). Changing a style in Word changes the
  whole document;
- **headings** are numbered by Word, so they renumber when sections move; those of the
  appendices are lettered;
- **equations** are Word equations (editable in Word's equation editor), converted from
  their Typst source, notations expanded. A numbered equation sits in a borderless
  three-column table, the usual way to number equations in Word;
- **figures, tables and equations** are numbered with Word fields, and each reference in
  the text is a cross-reference field to its target: select all and press F9 in Word to
  renumber after an edit;
- **footnotes** are real footnotes (or endnotes, when the layout says so); lists are Word lists; **links** are Word's hyperlink
  fields, in the *Hyperlink* style; page breaks are Word's;
- **the lists of symbols and acronyms** are tables, their symbols Word equations;
- **a table of contents** (or list of figures, of tables) is Word's own field: it shows the
  headings until Word, opening the file, offers to update the fields and adds the pages;
- **the language** of the document is the text's in Word, for its spelling and hyphenation;
- **comments** are Word comments on the same words, with their author, date, replies (as a
  thread) and whether they are resolved; a passage that would cut a formula, a footnote or a
  reference takes it whole, and a comment whose words are no longer in the text is left out
  (the warnings count them);
- **citations** are written as text (numbers or author–year, after the bibliography
  style; a CSL style's kind is read from its file), linked to the list of works cited at the end. Each is also a citation field of the
  kind Zotero and Mendeley write, holding the data of its works: their Word plugins see the
  citations (as works of the document, not of your library), and decker's Word import
  reads them back with their keys;
- **pictures** are embedded: PNG, JPEG and GIF as they are, SVG pictures, Typst figures
  and drawings made with decker drawn as pictures. The panels of a figure are a table
  without borders, a picture and its letter (*(b) Storm.*) in each cell; a reference to one
  is a link to its letter (*Figure 1b*).

What Word has no place for is said in the export's warnings: raw Typst or LaTeX blocks are
left out, and a figure whose file cannot be read keeps its place and caption. The files are checked by reading
them back with pandoc and LibreOffice, not yet with Word itself: tell us what Word makes
of yours. LibreOffice shows stray symbols at the alignment points of multi-line equations.

## LaTeX export

`deck-convert paper-latex report/ -o report-latex` writes `main.tex`, the bibliography, the
notations (`notations.tex`) and the figures. Compile it with `pdflatex main`, `bibtex main`,
then `pdflatex main` twice; `--compile` does it for you with the LaTeX installed on the
computer, and tells what LaTeX stopped on or left unresolved.

Links are `\href{address}{text}` and `\url{address}` with hyperref; with a class that
does not load it (`jfm`), the text keeps its address in a footnote, `\url` from the url
package.

The files of the document's `latex` folder are copied beside `main.tex`, with their
folders: put there what your LaTeX installation lacks, such as the class of a journal
(`jfm.cls`), its bibliography style (`.bst`) or a package of your own.

### Preview with LaTeX

**LaTeX**, in the toolbar (or **File ▸ Preview with LaTeX…**), shows the document as LaTeX
typesets it: the export is written to a temporary folder, compiled by the LaTeX of the
computer, and the pages of its PDF are shown in place of the editor. This is the check to
make before sending an article in a journal's class: the page view of the editor is
Typst's, close to it but not the same.

- It needs a TeX distribution (MiKTeX, TeX Live, MacTeX): `pdflatex` is used, or
  `lualatex` or `xelatex` when it is missing or when the layout's preamble loads system
  fonts (`fontspec`). The bibliography is run with `bibtex` (`biber` for biblatex), and
  LaTeX again until the references settle. The first preview of a document takes a few
  runs; the next ones are shorter, as LaTeX's own files are kept.
- The panel on the right lists what LaTeX **stopped on** (the message of its log, with the
  line of `main.tex`) and what is **to check**: what the export could not carry, references
  and citations LaTeX could not resolve, characters the font lacks. LaTeX often makes pages
  despite an error: they are shown, to see where it went wrong.
- **Refresh** (F5) exports the document as it is now, unsaved changes included, and runs
  LaTeX again. Escape goes back to the document.
- The folder of the project is given in the panel: `main.tex`, `main.log` and `main.pdf`
  are there to look at.

- **Formulas** are converted from Typst to LaTeX (amsmath, amssymb, bm): fractions, roots,
  scripts, matrices, cases, aligned lines, accents, the symbols of Typst. Notations become the
  commands of `notations.tex` (`velocity` → `\velocity`, `blq.thickness` → `\blqthickness`).
  A formula that cannot be converted is reported and written as its source.
- **References** are `\ref` with their name (`Section~\ref{…}`, `Appendix~\ref{…}` after
  `\appendix`), `\eqref` for equations;
  citations are `\cite`, or natbib's `\citep` where the class or the style wants it
  (author–date styles such as APA). BibTeX does not read a CSL style: the export cites as the
  built-in style of the same kind (numbers or author–date) and says so; give the journal's
  `.bst` in the layout's preamble.
- **Figures**: PNG, JPEG, PDF and EPS pictures are copied; SVG pictures, Typst figures and
  drawings made with decker are converted to PDF (by a `deck-convert` built with Typst).
  The panels of a figure are `subfigure`s of the subcaption package.
- **Classes**: `article` and the standard classes, and the classes of publishers, each with
  its title block as the publisher's template writes it and its bibliography style: `jfm`
  (Cambridge), `elsarticle` (Elsevier), `revtex4-2` (APS, AIP), `IEEEtran` (IEEE, journal or
  with the option `conference`), `llncs` (Springer's Lecture Notes), `svjour3` (Springer
  journals; its bibliography styles come with the journal's template: put them in the
  document's `latex` folder), `amsart` (AMS) and `acmart` (ACM; write each affiliation's
  country last, after a comma, as the class asks for it). Other class names are written
  like `article` under their name: tell us which ones you use.

Everything that could not be carried is listed as a warning. A few things to know:

- Typst writes `epsilon` and `phi` as ε and φ, so they become `\varepsilon` and `\varphi`.
- The running header and footer are written with `fancyhdr` (and `lastpage` for `{pages}`),
  at the place Typst sets them; the space around the headings is the layout's. With a
  journal's class, the class keeps its own.
- The `math_preamble` is not exported: define the same commands in the LaTeX preamble (the
  layout's `latex_class` has a `preamble` for that).
- A raw Typst block without a ` ```latex ` counterpart is written as a comment.
- A bibliography in Typst's own format (`.yml`) is not listed: BibTeX reads `.bib` files.
- The font of a styled piece of text (`font="…"`) is not exported, except a monospace one
  (`\texttt`); its color is, and its size as the nearest LaTeX size (`\small`, `\large`…).
