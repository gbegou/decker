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
| **Shapes** | Rectangle, ellipse, line, arrow, star… Type to write in the shape you just drew, or double-click it later. |
| **Freehand** | Draw with the button held. |
| **Curve** | Click the points. **Arrange, Edit points** changes them. |
| **Typst drawing**, **Plot** | A drawing made by code: see below. |
| **Code listing** | With colors. |
| **Outline**, **Bibliography** | Follow your sections and your citations. |
| **Slide number**, **Date**, **Footer** | Usually better in a [theme](layouts.md), once for all the slides. |

## The panel of an element

A click selects an element. The panel shows its place and size in points (a slide is 960 by 540), its
colors, and what is special to its kind. The first colors offered are
[those of the theme](layouts.md#the-colors-of-the-theme).

![A shape and its panel](../images/stage-element.png)

On a dark slide, a picture has a white background, so that the black axes of a plot can be read. To remove it, for a photo
cut out or a figure made for a dark page, uncheck **White background** in the panel of the picture.

![The check box White background](../images/stage-plate.png)

## Plots

**Insert, Plot** makes a plot of two curves, written with the package cetz-plot. Change the code in the panel:
the plot follows.

![A plot and its code](../images/stage-plot.png)

The first one takes a few seconds. The axes have the color of the text of the slide, so they show on a dark background
too.

For your data, a picture made by your usual program is often simpler. [Python](../python.md#figures) can make
figures that match the fonts of your document.
