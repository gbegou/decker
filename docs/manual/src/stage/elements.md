# What goes on a slide

![The Insert menu](../images/stage-insert.png)

What you insert lands in the middle of the slide, selected. If something is there already it lands on top:
drag it aside.

| | |
|---|---|
| **Text box** | Double-click to write in it. |
| **Picture…** | Copied into the presentation. PNG, JPEG, SVG or PDF. |
| **Video…** | MP4, WebM or an animated GIF. The panel says when it plays, whether it starts again, with or without sound. Give it a **still picture** for the handout. |
| **Table** | Double-click a cell to write; the panel adds rows and columns. |
| **Formula** | Write it in the panel, in [Typst's math](../write/formulas.md). |
| **Shapes** | Rectangle, ellipse, line, arrow, star… A shape can hold text. |
| **Freehand line** | Draw with the button held. |
| **Curve, point by point** | Click the points. **Arrange, Edit points** changes them. |
| **Typst drawing**, **Plot** | A drawing made by code: see below. |
| **Code listing** | With colours. |
| **Plan**, **References** | Follow your sections and your citations. |
| **Slide number**, **Date**, **Footer** | Usually better in a [theme](layouts.md), once for all the slides. |

## The panel of an element

A click selects an element. The panel shows its place and size in points (a slide is 960 by 540), its
colours, and what is special to its kind.

![A shape and its panel](../images/stage-element.png)

## Plots

**Insert, Plot** makes a plot of two curves, written with the package cetz-plot. Change the code in the panel:
the plot follows.

![A plot and its code](../images/stage-plot.png)

The first one takes a few seconds. The axes are black: on a dark background, add
`#set text(fill: white)` and a stroke of another colour to the code, or put the plot on a light
rectangle.

For your data, a picture made by your usual program is often simpler. [Python](../python.md#figures) can make
figures that match the fonts of your document.
