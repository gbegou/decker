# What goes on a slide

![The Insert menu](../images/stage-insert.png)

Whatever you insert goes into a suitable empty placeholder, or into free space next to what's already there. On a full
slide it lands on top. It's already selected, so you can drag it right away.

| | |
|---|---|
| **Text box** | Double-click it to type. |
| **Picture…** | PNG, JPEG, SVG or PDF. decker copies the file into the presentation. |
| **Video…** | MP4, WebM or an animated GIF. In the panel, choose when it plays, whether it repeats, and whether it has sound. Give it a **poster frame** for the handout. |
| **Table** | Start typing in the first cell. **Tab** goes to the next one, and you add rows and columns in the panel. |
| **Formula** | Type it in the panel, in [Typst's math](../write/formulas.md). You can [color part of it](slides.md#a-formula-or-a-citation-in-your-text). |
| **Shapes** | Rectangle, ellipse, line, arrow, star… Type to put text in the shape you've just drawn, or double-click it later. For arrows and open paths, choose the **Arrowheads** in the panel. |
| **Freehand** | Hold the mouse button and draw. |
| **Curve** | Click to place the points. To change them later, choose **Arrange, Edit points**. |
| **Chart** | A column chart. You type its numbers [in the panel](#charts). |
| **Typst drawing**, **Plot** | A drawing made with code. See [Plots](#plots). |
| **Code listing** | Your code, colored for its language. |
| **Outline**, **Bibliography** | Your sections, or the entries you cite. decker keeps them up to date. |
| **Picture credits** | Who made each [picture](#captions-and-credits), and which slides it's on. |
| **List of symbols** | The [notations](notations.md) your formulas use, with their meanings and units. |
| **Slide number**, **Date**, **Footer** | decker puts them on the slide's layout, so every slide that uses it gets them. If the layout or its [theme](layouts.md) has one already, decker tells you and adds nothing. |

## Changing an element

Click an element to see its panel. There you'll find its position and size in points, its colors, and settings for that type of
element. A slide is 960 by 540 points, unless you [choose another size](slides.md#slide-size).

![A shape and its panel](../images/stage-element.png)

### Colors and gradients

The colors offered first are [your theme's](layouts.md#theme-colors). **Transparency** goes up to 100 %,
where the color disappears altogether. Pictures have it too.

For a gradient, check **Gradient** and choose a second color:

- A **Linear** gradient follows the **Angle**: 0 runs to the right, 90 runs down.
- A **Radial** gradient spreads out from its **Center**.

**Add color** adds a color in between, up to six in all. The **Position** next to each color says how far along it
comes. Slide backgrounds can have gradients as well.

### Outlines and dashed lines

Check **Outline** to draw a line around a shape, a text box or a table's cells, or to change a line or an arrow. Under
its colors, you set its width in points and its style: solid, dashed, dotted or dash-dotted. Wider lines get
longer dashes.

### Pictures you change in another program

decker copies your picture into the presentation. If you keep the presentation as a
[folder](../files.md#a-folder-instead-of-a-file) and write a new version of the file there, for example by running your
plotting script again, the slide shows it right away.

### Pictures on a dark slide

On a dark slide, decker puts a white background behind each picture, so that you can still read a plot's black axes. If
your picture is a cut-out photo or was made for a dark page, uncheck **White background** in its panel.

![The White background check box](../images/stage-plate.png)

### Row heights in tables

All rows are the same height, unless you set a **Row height** yourself. If one has more text than fits, it grows and the others
share what's left.

## Captions and credits

You can store a caption and a credit with each picture, under **Picture caption**, **Credit**, **License** and **Link** in
its panel. They come back wherever you use the same picture, and they follow it when you [reuse a slide](reuse.md).

- **Show caption** prints the caption under the picture. If you then edit it on the slide, only this slide
  changes.
- **Show credit** prints the credit. Under **Credit position**, choose where it goes: under the picture, in a slide corner or in the
  footer.
- Many photo files already say who took them. If yours does, you'll see **Fill from file**, which copies that into the
  fields. decker reads it on your computer and sends nothing.

**Send to library** keeps the picture, with its caption and credit, in your [picture library](../library/pictures.md), ready for your next
talk. **Insert, Picture from library…** brings it back.

To credit everyone in one place, choose **Slide, New credits slide**. It lists all the credits with their slide numbers,
including any you don't show next to the picture, and keeps itself up to date.

Don't use the caption to describe the picture for people who can't see it. That's what the **alt text** is for.

## Charts

**Insert, Chart** makes a column chart. Type your numbers in the panel under **Chart data**, with one row per category and one
column per series. The chart changes as you type, and its scale always ends a little past your highest number. If you
make the box larger, the chart grows with it.

The first chart takes a few seconds. Until then, its box says "Drawing…".

![A chart and its table](../images/stage-chart.png)

- **Tab** goes to the next cell in the row, then to the buttons. **Enter** goes down a row, back to the column you started
  in. The arrow keys move between cells, and **Ctrl+Z** undoes the last change.
- **Add row** and **Add series** add one after the current cell. **Delete row** and **Delete series** remove the one
  you're in.
- **Series color** sets the color for the current cell's series. If you pick a theme color, it changes with the
  theme.
- Leave a cell empty if you have no value for it.

It's often quicker to paste from a spreadsheet; the table grows if it needs to. To replace everything, copy the cells
together with their row and column names, and paste them in the first cell. You can write numbers as `1,234.5` or
`1 234,5`.

decker can also show bar, line, area, scatter, pie and radar charts, if you [import them from PowerPoint](from-powerpoint.md). You
edit them in the same table. A scatter chart has two columns, across and up. In a pie chart, each row is a slice with its
own color.

## Plots

**Insert, Plot** makes a plot of two functions with the cetz-plot package. Edit the code in the panel and the plot
follows. If you resize its box, the plot is drawn again at the new size.

![A plot and its code](../images/stage-plot.png)

The first plot takes a few seconds. Its axes take the slide's text color, so you can read them on a dark background too.
To use your theme's colors in the code, write `theme.accent`, `theme.text`, `theme.quiet`, or `theme.color1` to
`theme.color5`. To make a drawing as large as its box, use `frame.width` and `frame.height`, as in
`#rect(width: frame.width / 2, height: frame.height)`.

To show your own data, a [chart](#charts) or a picture from your usual program is often enough. With
[Python](../python.md#figures), you can also make figures that match your document's fonts.
