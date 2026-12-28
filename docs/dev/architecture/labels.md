# Labels, and what is under the hood

How a person names an equation or a figure, and how the app shows the text that decker writes. Both parts are
built.

The aim is trust. A person who knows LaTeX and Typst should be able to look at what decker keeps and
what it will export, find their own names in it, and leave with it.

## What there was

| | |
|---|---|
| **Labels** | Equations, figures, sub-figures, tables, sections, theorems and listings can have one. It is in the file: `$$ E = m c^2 $$ {#eq:energy}`, and `@eq:energy` where it is referred to. |
| **The field** | **Label**, in Properties. Any text is taken, without a check. |
| **What has no label** | is offered after **@** with one made from its words (`fig:the-wave-tank`), and gets it when chosen. An equation gets `eq:1`, `eq:2`. |
| **Exports** | LaTeX writes `\label{eq:energy}` and `\autoref{eq:energy}`; Pandoc Markdown `{#eq:energy}` and `@eq:energy`; Typst `<eq:energy>`. |
| **Imports** | A label of LaTeX or Typst keeps its name (`eq:My_Label`). |
| **Source** | **View, Source** shows the Markdown of a document, or the TOML of a presentation, beside the pages. It can be edited. |

### What was wrong with it

All are corrected.

1. **Renaming a label breaks what refers to it.** Every `@eq:old` then says that the label does not exist.
2. **A bad label breaks the page.** Typst takes no `/` in a label: with `x/y`, the equation loses its label and
   the whole paragraph that refers to it is replaced by an error.
3. **A remark or an example is offered after @**, but prints no number, so the cross-reference is printed as missing.
4. **`eq:1` misleads**: it stays `eq:1` when the equation becomes number 4.
5. **The list after @ searches the label only**, not the caption, the formula or the number.
6. **The second label of an aligned LaTeX formula goes at import**, without a word: decker gives such a formula one
   number, and what refers to that line leads to the whole.
7. **The Typst export is hard to read.** `See @eq:energy` comes out as
   `See #box([#ref(<eq:energy>);]);<decker-a-2-0-4>`: the marks decker uses to find a click on the page are left in,
   and the layout is one line of several thousand letters.
8. **Source opens at the start of the document**, and does not follow the cursor.

## 1. Labels

In the code: `decker-doc` has what a label may be (`label.rs`), the change with its cross-references
(`edit/labels.rs`, the command `SetLabel`) and the numbers of a document (`numbers.rs`); `decker-session` has the
label decker would give (`label_names.rs`) and the list after **@** (`labels.rs`); the field is `LabelField.svelte`.

**The field.** Properties shows **Label** for each thing that prints a number, right under the formula for an equation:
**Tab** goes there from the formula. While it is empty, it shows in gray the label decker would give. Nothing is
written in the file until a label is typed or referred to.

**The label decker makes.** `kind:words`, without accents and without the words that tell nothing ("the", "of"), two
words at most.

| | From | Example |
|---|---|---|
| Section, figure, table, listing, theorem | the title, the caption or the name, as today | `fig:wave-tank` |
| Figure without a caption | the name of its picture | `fig:map` |
| Equation whose left side is one of the notations | the name of the notation | `eq:energy` for `E = m c^2` |
| Equation whose left side is one symbol | the symbol | `eq:E`, `eq:E_k` |
| Any other equation | the label of its section, or its title | `eq:method`, then `eq:method-2` |

**What is accepted.** Letters, digits and `: . _ -`, with a letter or a digit at both ends: what Typst, LaTeX and
Pandoc all read as it is. Accents are accepted when typed, and not made by decker, for old LaTeX. A label must be
the only one of its name, and not the key of an entry or an acronym, since both are written `@name`. A file with
other labels still opens, and **Problems** names them.

| When | The message |
|---|---|
| A letter that cannot be used | Could not change the label: "eq a" has a space. Use letters, digits and : . _ - only. |
| Already used | Could not change the label: another figure is labeled "fig:tank". Choose another label. |
| A sign at an end | Could not change the label: "eq:" has ":" at its end. A label starts and ends with a letter or a digit. |
| Key of an entry | Could not change the label: "knuth1984" is a citation key. Choose another label. |
| Emptied while in use | Could not remove the label: 3 cross-references use it. Change or delete them first. |

**Renaming.** Every cross-reference follows, in captions, cells and notes too, in one step: **Undo Rename label**.
It is not a tracked change, since nothing printed changes. When chapters are in files of their own, the rename
goes through all of them. Typst written by hand (a raw block, `definitions.typ`) is not touched; when the old name is
in a raw block, **Problems** says where.

**The list after @** shows the number, the label and the words, and finds by any of them: `@2`, `@energy`, `@tank`.

**Import** keeps labels as they are, except those with a letter that cannot be used, which are changed everywhere
and listed. The second label of an aligned formula leads to the number of the whole formula, and the import says so.

## 2. Under the hood

One panel and one switch, and no new window.

**The Source panel shows three forms** (View, Source; Ctrl+Alt+S), chosen at its top:

| | Shows | Can be edited |
|---|---|---|
| **decker** | the Markdown of the file, or the TOML of a presentation | yes |
| **Typst** | what the Typst export writes | no |
| **LaTeX** | what the LaTeX export writes; not for a presentation, which has none | no |

- The last two say above the text: "Read-only: decker writes this text from the document." There is a **Copy**
  button. They are read-only because decker cannot read back all that it writes there.
- **It follows the cursor.** The text of the paragraph, equation or slide element with the cursor is marked and in
  view. The other way, the page goes to what is clicked in the source.
- **Show in source**, in the menu of the right button on the page or the slide, opens the panel there.
- It has no options and writes no file. That is the export dialog ([PDF](pdf.md)); the panel only shows.
- The LaTeX is one text, also when chapters are in files of their own: the panel says the file of what has the
  cursor, as for the other forms. A picture has the name it gets in the export, and none is made.

**How it works.** `Call::SourceView` gives a text and the place of each block, slide and element in it
(`decker-session/src/source_view.rs`). The Markdown writer counts its lines. The TOML is written by a library that says
nothing, so the lines that start a slide or an element are counted (`decker-slides/src/format/places.rs`). The Typst
source is written twice, the second time with a mark at each end of a block, and the marks give the places
(`decker-typeset/src/source/places.rs`). So is the LaTeX (`decker-convert/src/latex/places.rs`): the text shown is the
one written without marks, and when the two differ the panel shows it without places. `decker-host` asks for it, since a
session does not know the other formats. A paragraph inside a theorem has a place inside that of the theorem. The window marks and finds with `ui/src/document/sourcePlaces.ts`.

The Typst and the LaTeX are made only while they show, half a second after the last change. The Typst **is not typeset**: an export compares
its pages with decker's and in rare cases writes another text ([Other formats](formats.md#the-typst-that-is-exported)).

For this to be worth reading, the **Typst export is cleaned**: `See @eq:energy`, no marks, the settings of the layout
one to a line. Everybody who exports gains by it. The pages must stay the same as decker's, and a test compares them.
(Done: [Other formats](formats.md#the-typst-that-is-exported).)

**Show labels** (View) writes the label of each thing in the margin of the page, as LaTeX's `showkeys`, and the entries
of the index, in italics. It is drawn by the window: never printed, never in a PDF. A click on a label opens its field.
What has no label shows nothing. In a document of two columns, the labels of the right column are in the right margin.
The places come from `Call::LabelMarks` (`decker-session/src/open/label_marks.rs`), for the pages on screen only.

**A formula** needs nothing new: its source is in Properties.

**In Stage**, nothing is numbered on a slide, so there are no labels. The panel and **Show in source** are the same.

### Left out

- Showing the exact text sent to Typst, with its marks: it teaches nothing about the export.
- Editing the Typst: it would need a perfect reader. Importing exists for that.
- A label on every equation by itself: it would fill the file with names nobody chose.

One thing to know: labels are in the PDF, as the targets of its links. A label such as `fig:kervella-setup` names
somebody even in an [anonymous file](pdf.md).
