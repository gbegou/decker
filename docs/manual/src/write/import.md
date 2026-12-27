# Importing

Choose **Import…** on the start screen or in the File menu. decker can read:

- **LaTeX** (`.tex`). Choose the main file; decker finds the files it includes, the bibliography and the pictures.
- **Word** (`.docx`), with tracked changes, comments and equations.
- **Markdown** (`.md`), as pandoc writes it.
- **Typst** (`.typ`), whether you wrote it by hand or [exported it from decker](export.md#typst-projects).

Next, choose where to save the new document. Your original file doesn't change.

When it's done, decker lists what it had to leave out, for example "The command \mybox is not supported: it was left
out." Read this list: for most papers it's short, and it tells you where to look.

For PowerPoint files, use [decker Stage](../stage/reuse.md#from-powerpoint). To import many files at once, use the
[command line](../command-line.md):

```text
decker import thesis.tex -o thesis.dkw
```

## Labels and chapters

Labels keep their names (`eq:energy`). If a label has a space or a character decker doesn't accept, decker changes it,
updates the cross-references, and adds it to the list. The same goes for labels on single lines of an aligned
formula: decker numbers the formula as a whole, and the cross-references point to that number.

If your thesis is split with `\include` (LaTeX) or `#include` (Typst), decker keeps
[one file per chapter](chapters.md), under the same names.

## From LaTeX

If the paper uses a journal class that decker knows, you get the matching layout.

If you've defined commands for your formulas (`\newcommand{\Rey}{\mathrm{Re}}`), in the preamble or in your own `.sty`
file next to the paper, they become [notations](notations.md). Change the symbol once and every formula follows.

Figures and tables go to the top of the page, as in LaTeX, unless the paper fixes them in place with `[h]`
or `[H]`. You can change this in the [layout](layout.md).

After importing, check these:

- your own commands, if they do something unusual;
- tables with a lot of manual spacing;
- figures drawn in LaTeX (TikZ). decker keeps their code in the `drawings` folder, and if LaTeX is installed, exporting to
  LaTeX turns them into PDFs. To see such a figure in decker, typeset its code yourself and leave the PDF next to
  it.

## From Word

- **Charts** become drawings. Double-click the drawing and select the chart to find its numbers in a
  [table in the panel](../stage/elements.md#charts). decker doesn't keep the Excel sheet behind it. Map charts come in
  as pictures.
- **SmartArt** becomes a drawing made of shapes, each with its text.
- **Text boxes** lose their box: the text goes after the paragraph the box was next to.
- **Shapes** become a drawing, with their text. If several float next to the same paragraph, they end up in one
  drawing. decker can't read shapes saved by Word 2007 or older; open the file in a newer Word and save it
  first.
- **EMF and WMF pictures** become SVGs. If decker says it couldn't draw part of one, compare it with the original.
- **Tracked changes** may arrive without an author or a date, because Word can strip these when it saves a file. decker
  tells you how many.
