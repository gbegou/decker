# Importing

On the start screen, or in the File menu, **Import…** reads:

- **LaTeX** (`.tex`): give the main file. The files it includes, the bibliography and the pictures come too.
- **Word** (`.docx`), with tracked changes, comments and equations.
- **Markdown** (`.md`), as pandoc writes it.
- **Typst** (`.typ`), written by hand or [exported by decker](export.md#typst-projects).

You choose the main file, then where to keep the new document. The first file is not changed.

A message then lists what was left out, for example "The command \mybox is not supported: it was left out." Read
it: the list is short for most papers, and tells you where to look. The layout of a known journal class is
recognized.

Tracked changes in a Word file may have no author or date: Word can remove them when a file is saved. The
message says how many.

Labels keep their names (`eq:energy`). One with a space or a sign that decker does not take is changed, with its
cross-references, and is in that list. So is a label on one line of an aligned formula: decker gives the
formula one number, and the cross-reference leads to it.

A thesis cut with `\include` (LaTeX) or `#include` (Typst) keeps [a file for each chapter](chapters.md), with the same
names.

The commands a LaTeX paper defines for its formulas (`\newcommand{\Rey}{\mathrm{Re}}`), in its preamble or in a
`.sty` file of its own beside it, become [notations](notations.md): change the symbol once, and every formula follows.
Figures and tables go to the top of the pages, as LaTeX puts them, unless the paper keeps them in place with `[h]`
or `[H]`: see [Layout](layout.md).

What usually needs a look after a LaTeX import: commands of your own that do something unusual, figures
drawn in LaTeX (TikZ), and tables with much hand-made spacing. The source of a figure drawn in LaTeX is kept in the
folder `drawings`. An export to LaTeX makes its PDF, when the computer has a LaTeX. To see it in decker, typeset the
source yourself, and leave the PDF beside it.

From a Word file:

- a **chart** becomes a drawing. Double-click it, then select the chart: its numbers are in a
  [table in the panel](../stage/elements.md#charts). The worksheet behind the chart is not kept. Of the newer kinds, only maps
  of regions come as pictures;
- **SmartArt** becomes a drawing made of shapes, each with its text;
- the text of a **text box** is placed after the paragraph the box stood beside;
- **shapes** drawn in Word become a drawing, with their text. Shapes that float beside one paragraph are one drawing.
  Shapes saved by Word 2007 or older are left out: open the file in a newer Word and save it first;
- a **picture of Windows** (EMF or WMF) becomes an SVG. Compare it with the original when the message says that
  something in it was not drawn.

PowerPoint files are imported in [decker Stage](../stage/reuse.md#from-powerpoint).

To import many files, use the [command line](../command-line.md):

```text
decker import thesis.tex -o thesis.dkw
```
