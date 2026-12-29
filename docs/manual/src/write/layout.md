# Page layout and journals

**View, Document and layout** opens the panel of the document; so does a click on
the title or the authors on the page. Its first part is the title, the authors, the abstract, the keywords and the
language. The second is the layout of the pages.

![The document in the layout of a journal](../images/write-layout.png)

## Starting from a journal

Choose a layout in **Template**: JFM, Elsevier, IEEE, APS (REVTeX), Springer, MNRAS, A&A, AAS, ACM, AMS and
others, or a plain article in A4 or US Letter. The pages change at once, and you can go back.

The pages on the screen are close to the journal's, not the same: the journal typesets your paper itself.
When you [export to LaTeX](export.md), decker writes for the journal's own class, with its commands for
authors and institutions.

## Writing a thesis or a book

Choose **Thesis** (A4) or **Book** (17 by 24 cm) in **Template**. Both have chapters, a page for the title, two sides,
i, ii, iii before the first numbered chapter, and equations and figures numbered by chapter. Then:

1. Write each chapter as a heading of level 1. For a preface, uncheck **Numbered** in its **Properties**.
2. Insert the [contents and the lists](writing.md#footnotes-contents-index) of figures and tables after the preface.
3. To print on one side, uncheck **Two-sided** and make the left and right margins equal.

The chapters can then be [kept in files](chapters.md), one for each.

A university often has rules for the margins: change them below.

## Changing the layout

Below that, everything can be changed: paper, margins, columns, font and size, line spacing, line numbers
for reviewers, headers and footers, the headings, how sections, equations and lists are numbered, the style
of citations. A field left empty keeps what the layout says.

The fonts of decker have the Latin, Greek and Cyrillic letters. Other scripts (Japanese, Arabic, an emoji) are printed with
a font of your computer, and a note names it: put the file of that font in the `fonts` folder of the document to
get the same pages everywhere. A warning lists the characters that no font has, and those of Arabic when there is only the font
of code for them, whose letters are all as wide.

Write a **number format** the way you want the first number to look: `1.1`, `1.1.`, `I.A.1`, `(a)`. A lone 1, a, A, i or
I counts, and everything else is printed as it is. So `Exercise 1` gives "Exercise 1", "Exercise 2", and
`Annexe A` gives "Annexe A", "Annexe B". References then say "Exercise 2" instead of "Section 2".

Useful ones:

- **Indent after headings**: whether the first paragraph after a heading starts with a **First-line indent**, like the
  others. **By language** does it in French and Spanish, where books do.
- **Math font**: leave it empty and formulas are set in the font that goes with your text, when there's one: Garamond-Math
  with EB Garamond, TeX Gyre Termes Math with Times. That font must be on your computer or in the `fonts` folder of the
  document. If it isn't, or if your text font has no match, decker uses New Computer Modern Math.
- **Caption name style** prints "Figure 2.1" in bold or in small capitals, and **Subcaption size** sets how large the
  captions of pictures side by side are: 0.9 for a little smaller than the text.
- **Line numbers**.
- **Line spacing**, for a double-spaced manuscript.
- **Watermark**: "Draft".
- **Chapter headings**: each heading of level 1 starts a page, under "Chapter 1".
- **Separate title page**: the title alone on the first page, which has no number.
- **Floating figures**: each figure and table with a caption moves to the top of its page, or of its column,
  as in most journals, and the text fills the place it left. Unchecked, they stay where you put them. In a document
  of two columns or more where a figure or a table spans the columns, only those that span them move.
- **Symbol links**: click a symbol in a formula of the PDF, and you go to its line in the
  [list of symbols](notations.md#using-them). The list also gives the page where each symbol first appears. It's on in
  the thesis layout, and does nothing if your document doesn't print the list.
- **Symbol list order**: the list of symbols follows the notations window, where you move entries up and down. You can
  also have it in **Alphabetical** order, Latin letters first and then Greek, or by **First use** in the text. The list
  of acronyms does the same.
- **Symbol list title**: leave it empty for "List of Symbols", or type your own, such as "Nomenclature".
- **Two-sided**, to print on both sides of the sheet and bind: the wider margin is on the side of the binding. With
  chapter headings, each chapter starts on a right-hand page, after a blank page when needed.
  The headers and footers are mirrored: what is on the right of a right-hand page is on the left of a left-hand one,
  so a page number is always on the outer edge. The same in the Word file.

## Headers and footers

Type what you want at the left, in the center and at the right of the header and the footer. In your text, these fields
print what they name:

| Field | Prints |
|---|---|
| `{page}`, `{pages}` | the page number, and how many pages there are |
| `{title}`, `{authors}`, `{date}` | what you entered for the document |
| `{chapter}`, `{section}`, `{subsection}` | the current chapter or section title |
| `{numbered chapter}`, `{numbered section}`, `{numbered subsection}` | the same with its number: "Chapter 2. The tides" |

So `{page} / {pages}` prints "12 / 80". If you misspell a field, it's printed as you typed it and **View, Problems**
tells you.

Heading 1 is a chapter if your layout has **Chapter headings**, and a section if it doesn't. A page before the first section of a
chapter shows the chapter's title instead.

When you print on two sides, you can give left-hand pages a header of their own: fill in **Left-page header left**,
**center** and **right**. The thesis layout does, with the chapter on left pages and the section on right pages. Leave
these fields empty to mirror the other header.

**Header in italics** changes the text, and **Header line** draws a line under it.

The first page of the document has no header, because the title is there; check **First-page header** if you want one. The
first page of a chapter never has a header.

The page number stays in the footer's center if you only write at its left or right. If you put `{page}` somewhere else, the
number moves there.

To set all this by hand, see [the layout in the source](../layout-options.md).

## Authors and institutions

Each author has a name, an e-mail and **Institutions**: write several with semicolons between them. Authors who write the
same institution share it, and it is printed once.
