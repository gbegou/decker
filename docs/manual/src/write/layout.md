# Page layout and journals

To change how your pages look, choose **View, Document and layout**, or click the title or the authors on the page. The
panel starts with your document itself: title, authors, abstract, keywords, date, language and editions. Scroll past them to
**Base layout**: everything about the pages is from there down.

![A paper in a journal's layout](../images/write-layout.png)

## Starting from a journal

Pick your journal in **Base layout**: JFM, Elsevier, IEEE, APS (REVTeX), Springer, MNRAS, A&A, AAS, ACM, AMS and others. There's
also a plain article in A4 or US Letter, and a **Technical report**: wider margins, headings in a font without serifs, and the title
and the current section at the top of each page. The pages change right away, and you can undo it.

What you see is close to the journal, not identical: the journal typesets your paper itself. When you
[export to LaTeX](export.md), decker uses the journal's own class, with its commands for authors and institutions.

## Writing a thesis or a book

Choose **Thesis** (A4) or **Book** (17 by 24 cm) in **Base layout**. Both have chapters, a title page and left and right
pages. Pages are numbered i, ii, iii until the first numbered chapter, and equations, figures, tables,
code listings and theorems are numbered by chapter. Then:

1. Make each chapter title a **Heading 1**. For a preface, uncheck **Numbered** in its **Properties**.
2. After the preface, insert the [contents and the lists](writing.md#footnotes-contents-index) of figures and tables.
3. If you'll print on one side only, uncheck **Two-sided** and make the left and right margins equal.

You can then [keep each chapter in its own file](chapters.md).

Universities often have rules for margins. You can change those below.

## Writing a letter

Choose **File, New from template** and pick **Letter**, or set **Base layout** to **Letter** in a document you already have. Your
document's title becomes the subject line, in bold. decker writes "Subject:" before it, or "Objet :" in French.

The other parts are paragraphs with a style of their own. In a letter, the style list in the toolbar also has **Sender**,
**Recipient**, **Place and date**, **Signature** and **Enclosures**. Start with the sender, the recipient and the date, in the order
you like: the subject goes right under them. In an address, **Enter** starts a new line, and a second **Enter** leaves it.
decker leaves room to sign above the signature, and writes "Enclosures:" for you.

In French, the recipient, the date and the signature go on the right. Change the document's language and they move.

## Changing the layout

You can change everything else further down: paper, margins, columns, fonts, line spacing, headings, headers and footers,
numbering and citation style. If you leave a field empty, the base layout decides. **Automatic** in an empty field means
that decker picks what fits.

The settings are in groups. Click a title, such as **Headings**, to open or fold its group: decker remembers which ones
you keep open. A dot on a folded group means you've changed something in it. If you don't know where a setting is, press
**Ctrl+Shift+P**, type its name or a word in it, such as "title page" or "plural", and press **Enter**.

- **Section number format**: type what the first number should look like: `1.1`, `1.1.`, `I.A.1` or `(a)`. decker counts with a
  1, a, A, i or I that stands alone, and prints the rest as it is. So `Exercise 1` gives "Exercise 1", "Exercise 2", and
  `Annexe A` gives "Annexe A", "Annexe B". References follow: "Exercise 2" instead of "Section 2". Lists and
  footnotes have a format too.
- **Line spacing**: the space between lines, compared with the text size. The A4 article has 0.65; about 1.3 looks
  double-spaced. **Line numbers** help reviewers.
- **Indent after headings**: whether the first paragraph after a heading starts with a **First-line indent**, like the
  others. **By language** does it in French and Spanish, where books do. You'll only see it once the indent isn't 0.
- **Math font**: leave it empty and decker uses the font that goes with your text, when there's one: Garamond-Math
  with EB Garamond, TeX Gyre Termes Math with Times. Without that font, or if your text font has no match, decker uses New Computer
  Modern Math. The field also lists the math fonts on your computer. If you choose one, decker copies it into the
  document's `fonts` folder, so your pages are the same everywhere. If you then share the document, the font goes with it, so
  check that its license allows that.
- **Watermark**: a word across each page, such as "DRAFT".
- **Chapter headings**: each Heading 1 starts a new page, under "Chapter 1".
- **Separate title page**: puts the title alone on the first page, which has no number.
- **Figures at top**: moves each figure and table with a caption to the top of a page or column, as most journals do. The
  text fills the space it leaves. **Figures at foot** sends them down instead. Check both, as in the Thesis layout, and
  each one goes to the nearest. Leave both unchecked and they stay where you put them, or
  [choose for one figure](figures.md#where-a-figure-goes). If your document has several columns and a figure or a table
  spans them, only the ones that span the columns move.
- **Two-sided**: for pages you'll print on both sides and bind. The inside margin is on the binding side, and the headers and
  footers are mirrored, so a page number at the outer edge stays there. With **Chapter headings**, each chapter starts on a
  right-hand page, after a blank page if needed. A Word export does the same.
- **Symbol links**: click a symbol in a formula in the PDF, and you go to its line in the
  [list of symbols](notations.md#using-them). The list also says on which page each symbol first appears. This is on in
  the Thesis layout, and does nothing if your document doesn't print the list.
- **Symbol list order**: **Notations window** keeps the order you see there, where you can move entries up and down.
  **Alphabetical** goes by symbol, with Latin letters before Greek ones, and **First use** follows your text. The list of
  acronyms uses the same choice.
- **Symbol list title**: leave it empty for "List of Symbols", or type your own, such as "Nomenclature".

### Captions and cross-references

The group **Captions** decides how "Figure 1. The tank" looks under a picture. **Cross-references** decides what your text
says when it refers to that figure. Both show an example that changes as you choose.

At the top of each group, **Options for** says what you're changing. Start with **All kinds**. Then pick one, such as
**Table** or **Lemma**, if it should look different: it's marked *(own options)* from then on. Whatever you leave on
**As for all kinds** follows the rest.

In **Captions**:

- **Starts with**: **Word and number** is "Figure 1", **Short word and number** is "Fig. 1". You can also have the number only,
  or nothing. An equation has the number only until you change it here.
- **Separator**: what goes between the number and the caption. By itself it follows your language: "Figure 1. The tank" in
  English, "Figure 1 – La cuve" in French.
- **Word and number style** is for the "Figure 1" part, which you might want in bold. **Size** is compared with your text:
  0.9 is a little smaller.
- **Position**: tables have their caption above and figures below, until you choose. **Alignment** centers a short caption and
  justifies a long one, unless you pick something else.
- **Word** and **Short word** are there once you've picked a kind. Type what you'd rather call it, such as "Plate" and "Pl."
  Fill in **Plural** and **Short plural** too, or "Plates 1 and 2" becomes "Plate 1 and Plate 2".

In **Cross-references**:

- **Form** has the same choices as **Starts with**, plus **Number in parentheses**, "(1)", and **Section title**. If your captions
  say "Thm. 1", choose the short word here too.
- **Page number** adds the page: "Figure 1 on page 12".
- **First letter**: French, Spanish, Italian and Portuguese write "la figure 1" with a small letter, and a capital where a
  sentence starts. English and German always have a capital.
- **Word and number together** keeps "Figure" and "1" on the same line.
- **PDF links**: click "Figure 1" in the PDF, and you go to the figure. Uncheck it if you only print.

[One cross-reference](references.md#changing-one) can differ from all this.

Journal layouts have their journal's own captions: "Fig. 1" in IEEE, "TABLE I" over a table. If you export to LaTeX for a
journal, its class still decides how captions look there, and decker tells you when that differs from what you chose. A Word
file keeps all your choices. Pandoc keeps the words and separators, but chooses the size, style and position itself.

### Calibri and Arial

If your text is in Calibri, decker prints it in Carlito. For Arial and Helvetica, it uses Liberation Sans. Each letter is as
wide as in the original, so your lines end at the same words. A Word file in one of these fonts keeps it when you import it, and when you
export it again. To print in the original font, put its file in the document's `fonts` folder.

### Fonts for other scripts

decker's own fonts have the Latin, Greek, Cyrillic, Hebrew and Arabic letters. Arabic is printed in Noto Naskh Arabic,
unless the font you chose for the text has Arabic letters too. For anything else, such as Japanese, Hindi or emoji,
decker borrows a font from your computer and tells you its name. To get the same pages on every computer, put that font
file in the document's `fonts` folder.

If no font has a character, a warning tells you which one. You also get a warning when the only font
decker finds, for Georgian for example, is the one for code, where all letters have the same width.

## Headers and footers

Type what you want at the left, in the center and at the right. decker replaces these fields:

| You type | You get |
|---|---|
| `{page}`, `{pages}` | the page number, and how many pages there are |
| `{title}`, `{authors}`, `{date}` | what you entered for the document |
| `{chapter}`, `{section}`, `{subsection}` | the current chapter or section title |
| `{numbered chapter}`, `{numbered section}`, `{numbered subsection}` | the same with its number: "Chapter 2. The tides" |

So `{page} / {pages}` prints "12 / 80". If you misspell a field, decker prints it as you typed it and tells you in
**View, Problems**.

A Heading 1 is a chapter if you've checked **Chapter headings**, and a section if you haven't. On a page before a chapter's
first section, `{section}` prints the chapter title.

**Italic header** and **Header line** change how the header looks.

**The page number** is in the footer's center. It stays there when you add text at the left or right, and moves
if you type `{page}` somewhere else in the footer. If you type something else in the center, it replaces the number. To
have no number at all, uncheck **Page numbers**.

**Left-hand pages** can have their own header. Check **Two-sided**, then fill in **Left**, **Center** and **Right** in the
group **Left-hand pages**. The Thesis layout uses them to put the chapter on left pages and the section on right ones. Leave them empty
to mirror the other header.

**The first page** has no header, because the title is there. Check **First-page header** if you want one. A page where a
chapter starts never has one.

You can also [write the layout in the source](../layout-options.md).

## Authors and institutions

Each author has a name, an email address and **Institutions**. Put semicolons between several institutions. If two authors
share one, type it the same way for both, and decker prints it once.
