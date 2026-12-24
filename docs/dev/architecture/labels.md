# Labels, and what is under the hood

How a person names an equation or a figure, and how the app shows the text that decker writes. The first part is
built. The second is a proposal, and waits for an answer to the [questions](#questions-for-the-owner).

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

The first six are corrected; the last two belong to the second part.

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

**The label decker makes.** `kind:words`, without accents, three words at most.

| | From | Example |
|---|---|---|
| Section, figure, table, listing, theorem | the title, the caption or the name, as today | `fig:wave-tank` |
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
It is not a tracked change, since nothing printed changes. When a document is made of chapter files, the rename will
go through all of them. Typst written by hand (a raw block, `definitions.typ`) is not touched; when the old name is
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
| **LaTeX** (Write) | what the LaTeX export writes | no |

- The last two say above the text: "Read-only: decker writes this text from the document." There is a **Copy**
  button. They are read-only because decker cannot read back all that it writes there.
- **It follows the cursor.** The text of the paragraph, equation or slide element with the cursor is marked and in
  view. The other way, the page goes to what is clicked in the source.
- **Show in source**, in the menu of the right button on the page or the slide, opens the panel there.
- It has no options and writes no file. That is the export dialog ([PDF](pdf.md)); the panel only shows.

For this to be worth reading, the **Typst export is cleaned**: `See @eq:energy`, no marks, the settings of the layout
one to a line. Everybody who exports gains by it. The pages must stay the same as decker's, and a test compares them.
(Done: [Other formats](formats.md#the-typst-that-is-exported).)

**Show labels** (View) writes the label of each numbered thing in the margin of the page, as LaTeX's `showkeys`. It is
drawn by the window: never printed, never in a PDF. A click on a label opens its field. What has no label shows
nothing.

**A formula** needs nothing new: its source is in Properties. In the Source panel, it can be seen in LaTeX.

**In Stage**, nothing is numbered on a slide, so there are no labels. The panel and **Show in source** are the same.

### What it costs

| | Size | Why |
|---|---|---|
| Typst and LaTeX in the panel | small | both texts are made in memory already |
| Following the cursor, Markdown and Typst | small to medium | the Typst writer notes where each block goes; the Markdown writer must learn to |
| Following the cursor in LaTeX | medium | its writer notes nothing yet: first version without |
| Show labels | medium | the place of each block is known; the window has to be told |
| Clean Typst export | medium | the marks are written in many places |
| Editing the Typst or the LaTeX | large, not proposed | would need a perfect reader; importing exists for that |

A long document is written again each time it changes. The two exports are made only while they are shown, and after
a pause in the typing.

### Left out

- Showing the exact text sent to Typst, with its marks: it teaches nothing about the export.
- A label on every equation by itself: it would fill the file with names nobody chose.

One thing to know: labels are in the PDF, as the targets of its links. A label such as `fig:kervella-setup` names
somebody even in an [anonymous file](pdf.md).

## Questions for the owner

1. **Equations without a label**: a gray suggestion, written only when used (proposed), or a label written at once for
   every numbered equation?
2. **LaTeX in the panel**: worth having from the start, or Typst first?
3. **Order**: labels, then the clean Typst export, then the panel, then **Show labels**. Is something more pressing?
