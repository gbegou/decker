# Moving a course from PowerPoint

You can bring in a whole course and carry on with it in decker. Most slides arrive as they were. Plan some time to go through
the others: this page says what to look at first.

## Import it

Choose **Import PowerPoint…** on the start screen or in the File menu, and pick your `.pptx`. Text, formulas, notes,
tables, pictures, videos, sections, builds and transitions come too. decker then lists anything it couldn't import: keep
that list open while you check.

If you have a file for each lecture, the [command line](../command-line.md) does them one after the other:

```
decker import lecture-1.pptx -o lecture-1.dks
```

## Compare the two

Export both to PDF, one page per slide, and put them side by side. In decker, that's **File, Export as PDF…** with the
**Edition** set to **Every slide**. In PowerPoint, make sure hidden slides are printed too, or the pages won't match.

Look at these three things first, because they affect many slides at once.

### 1. Fonts

So that your talk looks the same everywhere, decker doesn't use the fonts on your computer. It shows Calibri in Carlito, and
Arial and Helvetica in Liberation Sans. Their letters have the same width, so your lines end where they did. It
replaces any other font it doesn't have with the closest one it does. **Problems** tells you which. Your presentation still says
Calibri or Arial, and so does a PowerPoint file you export from it.

If the new letters are wider, a text can run out of its box: **Problems** lists those boxes. Don't fix them one by one. First
[add the original font](layouts.md#changing-the-font) to the presentation, and most of them go away. If you don't have
it, add a free one with letters of the same width and decker uses it by itself, such as Liberation Serif for Times New Roman.

For the boxes that are left, turn on **Shrink to fit**, or make them wider. If a short label breaks over two lines, turn on **No
line wrap**.

A text that PowerPoint had shrunk to fit is shrunk here too. If it comes out at a very different size, decker names the slide:
a font is probably missing.

### 2. Slide numbers and footers

These are sometimes typed on every slide, so they don't follow when you move slides. If decker finds some, it offers
**Automatic numbers and footers**: it puts one of each in the layout and removes the typed ones. You can do it later from
the Insert menu.

Hidden slides are kept, but only in the handout. On paper they get a number between two others, such as 12.1, so "look at
slide 13" means the same slide on the screen and on the handout. See [Slide numbers](slides.md#slide-numbers).

### 3. Builds

Go through the slides that have a star in the strip on the left. Choose **View, Show next click** to see each click. decker has fewer effects
than PowerPoint, so some of yours are replaced by a simpler one. If a text doesn't appear in the order you had, type the clicks
yourself under [Paragraph clicks](builds.md#making-one).

## Then the details

- **Formulas** stay formulas, and you can edit them. If one is too small, check **Displayed formula** in its panel.
- **Charts** become Typst elements, with their numbers in a [table in the panel](elements.md#charts).
- **SmartArt** becomes a group of shapes, each with its text.
- **Tables** keep the colors from their table style, as shades of the theme, so they change if you change the theme.
- **Background pictures** go on the [theme or the layout](layouts.md), behind everything else. If a slide had its own
  background, it keeps it.
- **Recolored pictures** are saved in their new colors if they were turned into shades of one or two colors. decker lists any
  others, which keep their original colors.
- **Objects from other programs** become pictures.
- **Macros** are left out. You can write new ones [in Python](../macros.md).

Gradients and transparency stay as they are.

Once one lecture looks right, you can give the others [the same layouts](layouts.md#sharing-layouts).

## If you still need PowerPoint

**File, Export as PowerPoint…** writes a `.pptx` for a colleague. Check it before you send it: see
[PowerPoint](outputs.md#powerpoint). Keep the decker file as the one you work in.
