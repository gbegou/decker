# Reusing slides

**Slide, Reuse slides…** asks for a presentation (`.dks`, or a PowerPoint `.pptx`) and shows
its slides. Click those you want.

![Choosing slides of another talk](../images/stage-slides-from.png)

**Formatting** says how they come:

- **Use current layouts**: they take the layouts of this talk that have the same names.
- **Keep source formatting**: they keep their formatting and their own layouts.

The pictures, the notations and the entries they cite come too.

## From PowerPoint

**Import PowerPoint…**, on the start screen or in the File menu, makes a new presentation from a `.pptx`, with its
layouts, notes, builds and transitions. A message lists what could not be imported.

decker does not use the fonts of your computer, so that the talk looks the same everywhere. For Calibri, Arial or another
font it does not come with, it uses the nearest it has, and the message names it. Letters can then be wider than in PowerPoint: turn on
**Shrink to fit** where a text runs out of its box, or [add the font](layouts.md#the-font) to the presentation.

A chart becomes a Typst element: its numbers are in a [table in the panel](elements.md#charts). SmartArt becomes a group of
shapes, each with its text. A table keeps the colors of its style, as shades of the theme: they change when you change
the theme. A picture behind the slides is on the [theme or the layout](layouts.md), at the back, unless the
slide has a background of its own. A gradient keeps its first and last colors, along a line. A color you can see through is mixed
with the background of the slide, since decker has no transparency. An object of another program becomes its picture.
