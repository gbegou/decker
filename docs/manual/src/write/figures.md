# Figures, tables and drawings

This page also covers [computer code](#computer-code). To refer to any of them in your text, see
[Cross-references and citations](references.md).

## A figure

Choose **Insert, Figure…** and pick a picture (PNG, JPEG, SVG or PDF), or paste one. decker copies it into your
document, so you can move or delete the original.

The cursor is now in the **caption** under the picture. Type it, then press **Enter** to carry on with your text.

Click the picture whenever you want its panel back.

![A figure and its panel](../images/write-figure.png)

- **Alt text** describes the picture for people who can't see it; a screen reader reads it aloud. Many journals ask
  for it.
- **Crop** trims the edges.
- **Add panel…** puts another picture beside this one, as figure (a), (b)…
- **Panel width** makes one panel wider than the others, as a percentage of the figure: 30 and 70 fill a line, and a
  panel that doesn't fit starts a new line. Leave it empty and decker shares the room.
- **Width** is a percentage of the text width.
- **Landscape page** turns the page sideways. **Span all columns** uses the full page width in a two-column layout.
- **Label** is the name you use to [refer to the figure](references.md).

### Where a figure goes

A figure stays where you put it, unless your [layout](layout.md) sends them all to the top or the foot. To decide for a
single figure or table, use **Position**: **In text** (where you put it), **Page top**, **Page foot** or
**Separate page**. When a figure moves, the text fills the space it leaves.

LaTeX and Typst exports keep the position. In Word, a figure stays where you put it.

Letters in an SVG picture print in the font the picture asks for, if decker comes with it or you put its file in the
document's `fonts` folder. Otherwise decker picks the closest one it has: a font without serifs for Arial, for example. The PDF always
looks like the page.

### Picture captions and credits

You can store a [caption and a credit](../glossary.md#caption-and-credit) with the picture itself. They stay with it wherever
you use it, whether or not you print them:

- **Picture caption** is the caption every figure with this picture starts from. If you change it, the figures that
  still have the old wording change too. What you type under a figure on the page belongs to that figure only.
- **Credit**, **License** and **Link** say who made the picture and how you may use it: `Ana Le Gall, Ifremer`,
  `CC BY 4.0`.
- **Show caption** and **Show credit** print them under this figure. The credit is small, on the right.

Many photo files already say who took them. If yours does, the panel shows it, and **Fill from file** copies it into
the empty fields. decker reads this on your computer and sends nothing.

If you use a picture in several documents, **Send to library** keeps it, with its caption and credit, in your [picture
library](../library/pictures.md). **Insert, Picture from library…** puts it in another document. The caption it keeps is the one
in **Picture caption** or, if that field is empty, what you typed under the figure.

To print all the credits in one place, choose **Insert, List of picture credits**. The list says which figures each
credit is for, and includes the ones you don't show under a figure.

## A table

**Insert, Table** gives you three columns and three rows. Type in the cells and press **Tab** to move to the next one;
in the last cell, Tab adds a row. While you work in a table, dotted lines show its cells and the header row is tinted.
They don't print.

To add a caption, click **Caption** above the table, or press **↑** in the first row.

![A table and its panel](../images/write-table.png)

With the cursor in a cell, use the panel to align the **column**, set its width, choose how many **header
rows** there are, or merge the cell with its neighbor. You can add and delete rows and columns there or in the
**Table** menu.

You can also paste cells from a spreadsheet. The table grows if it needs to.

If a table is too wide for the page, decker first moves its columns closer together. If they still don't fit, cells go
on several lines and each column stays as wide as its longest word. If that isn't enough, decker prints the table
smaller, down to 70% of the text size. When a table still doesn't fit, you'll see it
in **View, Problems**: shorten the longest words, or check **Landscape page**. Column widths you set yourself don't
change.

decker keeps a table together if it's shorter than half a page. A longer one can continue on the next page, with its
header rows repeated.

## A drawing

**Insert, Drawing** opens a drawing area with decker Stage's tools: boxes, arrows, text, formulas, pictures and
charts.

![Making a drawing](../images/write-drawing.png)

**Chart** adds a column chart. Type the numbers in the panel or paste them from a spreadsheet, as you would
[in decker Stage](../stage/elements.md#charts).

Click **Done** to go back to the text. To change the drawing later, double-click it, or select it and choose
**Insert, Edit drawing**.

## Computer code

Choose **Insert, Code listing** and type or paste your code in the panel. If you also give the language (`python`,
`c`), decker colors the code.

Fill in **Caption** in the panel to get "Listing 1. How the tide is computed" under the code, and **Label** to
[refer to it](references.md#labels). Once it has a caption, you can also edit that on the page.

## Typing before or after a figure

The arrow keys stop on a code listing, which you can then delete, or change in the panel.

If your document starts with a figure, a table, a listing or an equation, press **↑** in it to add a paragraph above. If it
ends with one, press **↓** to add a paragraph below.
