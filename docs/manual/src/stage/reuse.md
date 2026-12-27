# Reusing slides

To bring in slides from another talk, choose **Slide, Reuse slides…** and pick a presentation (`.dks`, or a PowerPoint
`.pptx`). decker shows its slides; click the ones you want.

![Choosing slides from another talk](../images/stage-slides-from.png)

Under **Formatting**, choose how they should look:

- **Use current layouts** gives them this talk's layouts, matched by name. If this talk has no layout with that
  name, the slide keeps its own, and decker tells you.
- **Keep source formatting** leaves them as they are and brings their layouts along.

Their pictures, notations and cited entries come with them.

## From PowerPoint

To turn a whole `.pptx` into a new presentation, choose **Import PowerPoint…** on the start screen or in the File menu.
Layouts, notes, builds and transitions come too. decker then lists anything it couldn't import.

Check these after an import:

- **Fonts.** So that your talk looks the same everywhere, decker doesn't use the fonts on your computer. It replaces Calibri,
  Arial and any other font it doesn't have with the closest one it does, and tells you which. If the new letters are
  wider and a text runs out of its box, turn on **Shrink to fit**, or [add the original font](layouts.md#changing-the-font) to the
  presentation.
- **Charts** become Typst elements, with their numbers in a [table in the panel](elements.md#charts).
- **SmartArt** becomes a group of shapes, each with its text.
- **Tables** keep the colors from their table style, as shades of the theme, so they change if you change the theme.
- **Background pictures** go on the [theme or the layout](layouts.md), behind everything else. If a slide had its own
  background, it keeps it.
- **Objects from other programs** become pictures.

Gradients and transparency stay as they are.
