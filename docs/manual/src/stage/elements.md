# What goes on a slide

![The Insert menu](../images/stage-insert.png)

What you insert comes in selected, where the slide has room: in an empty placeholder that suits it, or beside what is
there. On a full slide it lands on top; drag it where you want it.

| | |
|---|---|
| **Text box** | Double-click to write in it. |
| **Picture…** | Copied into the presentation. PNG, JPEG, SVG or PDF. |
| **Video…** | MP4, WebM or an animated GIF. The panel says when it plays, whether it starts again, with or without sound. Give it a **poster frame** for the handout. |
| **Table** | Type at once: the cursor is in the first cell, and **Tab** goes to the next. The panel adds rows and columns. |
| **Formula** | Write it in the panel, in [Typst's math](../write/formulas.md). |
| **Shapes** | Rectangle, ellipse, line, arrow, star… Type to write in the shape you just drew, or double-click it later. An arrow or an open path has its **Arrowheads** in the panel. |
| **Freehand** | Draw with the button held. |
| **Curve** | Click the points. **Arrange, Edit points** changes them. |
| **Chart** | Columns whose numbers are in a table in the panel: see below. |
| **Typst drawing**, **Plot** | A drawing made by code: see below. |
| **Code listing** | With colors. |
| **Outline**, **Bibliography** | Follow your sections and your citations. |
| **Picture credits** | The list of whose [pictures](#captions-and-credits) are on which slides. |
| **Slide number**, **Date**, **Footer** | Usually better in a [theme](layouts.md), once for all the slides. |

## The panel of an element

A click selects an element. The panel shows its place and size in points (a slide is 960 by 540), its
colors, and what is special to its kind. The first colors offered are
[those of the theme](layouts.md#the-colors-of-the-theme). **Transparency** goes from 0 to 100 %: at 100 % the color is not seen. Pictures have it too.

Tick **Gradient** to go from this color to a second one. **Linear** goes in the direction of the **Angle**: 0 goes to the right, 90
down. **Radial** goes in circles from its **Center**. **Add color** puts another color in between, up to six; the number beside each
is its **Position** on the way. Backgrounds have gradients too.

The rows of a table share its height. A row whose text needs more is higher, and the others share the rest.

![A shape and its panel](../images/stage-element.png)

On a dark slide, a picture has a white background, so that the black axes of a plot can be read. To remove it, for a photo
cut out or a figure made for a dark page, uncheck **White background** in the panel of the picture.

![The check box White background](../images/stage-plate.png)

## Captions and credits

A picture has a caption and a credit of its own, whether you show them or not. They are in its panel: **Picture caption**, **Credit**,
**License**, **Link**. They come back wherever you use the same picture, and go along when you [reuse a slide](reuse.md).

- **Show caption** prints the caption under the picture. What you then write on the slide is for this slide alone.
- **Show credit** prints the credit, and **Credit position** says where: under the picture, in the corner of the slide or in
  its footer.
- **Fill from file** appears when the file of the picture says who made it. decker reads it on your computer and sends
  nothing.

**Slide, New credits slide** adds a slide with all the credits and the slides they are for, those you did not show
too. It follows your changes.

The **alt text** is something else: it describes the picture to people who cannot see it.

## Charts

**Insert, Chart** makes a column chart. Its numbers are in the panel, under **Chart data**: a row for each category, a
column for each series. The chart follows what you type.

![A chart and the table of its numbers](../images/stage-chart.png)

- **Tab** goes to the next cell of the row, then to the buttons. **Enter** goes down, to where you began the row. The
  arrows go from cell to cell. In a cell, **Ctrl+Z** takes back the last change.
- **Add row** and **Add series** add after the cell the cursor was in. **Delete row** and **Delete series** take that one out.
- **Series color** is for the series of that cell. A color of the theme follows the theme.
- An empty cell is a missing value.

You can paste cells copied from a spreadsheet: the table grows if it must. Copy the names too, those above and those on
the left, and paste in the first cell: your table then replaces all there was. Numbers may be written `1,234.5` or `1 234,5`.

The charts of an [imported presentation](reuse.md) have the same table: columns, bars, lines, areas, points (across and
up, in two columns), pies and radars. In a pie, each row is a slice, with its color.

## Plots

**Insert, Plot** makes a plot of two functions, written with the package cetz-plot. Change the code in the panel:
the plot follows.

![A plot and its code](../images/stage-plot.png)

The first one takes a few seconds. The axes have the color of the text of the slide, so they show on a dark background
too. In the code, `theme.accent`, `theme.text`, `theme.quiet` and `theme.color1` to `theme.color5` are the colors of the
theme.

For your data, a [chart](#charts) will often do, or a picture made by your usual program. [Python](../python.md#figures) can make
figures that match the fonts of your document.
