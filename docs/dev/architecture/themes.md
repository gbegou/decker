# Themes and pictures of layouts

**A proposal, being built in the order below** (December 2026). It answers P12 of the
[second audit of use](../audits/2026-12-use-2.md): layouts are chosen by their names, without a picture, and there is
one theme. [What is left to the owner](#to-decide) is at the end. How layouts and themes work today is in
[Slides](stage.md).

In short:

1. **Show each layout as a picture**, where layouts are edited and where a slide takes one. Small, and useful at once.
2. **Make a theme something one can change.** Today it is not: the colors of the starting theme are written in each
   layout and each shape. This comes before any second theme.
3. **Then offer four themes**, shown on the person's own slides.
4. **Write does not get themes.** Its **Template** is that choice already.

The picture below is a mock-up: the window is that of the app, and the slides in it were drawn by decker, from
presentations written by hand for this page. Only their arrangement in the window is made up.

## Pictures of layouts

**Built** (step 1). In **Layouts and themes** each layout shows its page, and the theme its colors; **Layout** in the panel
of a slide opens the same pictures, and so does **New slide** in the menu of a slide. They are in
[the manual](../../manual/src/stage/layouts.md#the-layout-of-a-slide); how they are made is in
[Slides](stage.md#slides-and-layouts-from-another-presentation).

- **What a picture shows**: the page of a slide that uses the layout, with "Title", "First point"… in its places, in
  their font, size and color. An empty page would not tell "Title only" from "Blank".
- **For the keyboard and a screen reader**, the list is a list of names: the picture is decoration.

## What a theme is

A theme is what one changes to give the same slides another appearance: fonts, colors, background, the marks on every
slide. The content stays, and so does the layout of each slide.

The model has this (`Theme`, `Layout::resolved`), and **Apply layouts…** replaces a theme by that of another file.
Four things stopped it from working. Three are corrected (steps 2 and 3):

| What happened | Why | What to do |
|---|---|---|
| In a new presentation, change **Accent color** of the theme: only the header of a table changes. The bar of the title slide, the rule under titles and the section slides stay blue | The starting theme writes the color itself in each layout and shape (`starter.rs`) | **Colors by role**, below |
| Change **Text size** of the theme: nothing changed in the talk that was tried | Each layout repeated the size, the weight and the color of its title and text, though they are those of the theme | **Built.** The starting layouts, and those that are added, say only what differs; so do the places of the theme's titles and texts. In the panel of a layout, **Reset to theme** takes back what it changed |
| Apply a theme whose titles are elsewhere: the titles of the slides stayed where they were | Each text box keeps a rectangle of its own; only **Layout** in the panel of a slide moved it | **Built.** A box still at the place its old layout gave it moves to the new one. A box the person moved stays, and **Reset to layout** puts it back |
| On a dark background, the caption of a picture was black, and so are the axes of a figure with no background | A caption did not take the text color of the theme. The figure is a file, with colors of its own | **Built** for the caption. For figures, see [Dark slides](#dark-slides-and-figures) |

The first two rows were seen in the app, the third read in the code (`apply_design`), the fourth seen on slides drawn
for this page.

### Colors by role

A color in a slide, a layout or a theme is either a fixed color or **one of the theme's**:

```toml
[themes.style]
color = "#1c2130"          # the role "text"
accent = "#1f4e8c"
quiet = "#565e70"          # new
palette = ["#1b7a74", "#bf730c", "#b3322c", "#694e9e"]

[[themes.elements]]
type = "shape"
fill = "accent"            # was "#1f4e8c"
```

- The roles: `text`, `background`, `accent`, `quiet` (the foot, a subtitle), and `color1` to `color4` of the palette.
- The color field first offers the theme's colors, then **Other color…**. The palette is in the model today and shown
  nowhere.
- A word colored with a role follows the theme. A word given a fixed color keeps it.
- PowerPoint has the same idea. Its theme colors are read as fixed ones today; they could stay roles both ways.
- Files written so far go on opening: a fixed color stays valid. An older decker refuses a file with
  roles. For a `.dks` file the number of its format goes up, so that it says "saved by a newer version"; a folder has no
  such number, and the older decker would only say that a color is wrong.

This is the larger part of the work, because colors are in texts, shapes, tables, builds, the exporters and Python.

## The themes to offer

![Four themes on the person's own slides](images/themes-themes.png)

**Slide, Change theme…** shows each theme on three slides of the open talk: a choice made on one's own formulas and
figures, not on a sample. **Open file…** takes the theme of a `.dkl` file or of another talk, and is what **Apply
layouts…** is now. One undo takes it back.

| Theme | For |
|---|---|
| **Plain** | today's, and the one a new talk has |
| **Night** | a dark room, a large screen |
| **Paper** | the font of a paper in LaTeX, for formulas that look like those of the article |
| **Banner** | titles in a colored band, as many institutes have |

- Four, not twenty: each must be right on every layout, in PowerPoint and with every kind of element, and stay so.
- They use the fonts decker comes with, so that a talk is the same on every computer.
- An institute's own theme is a `.dkl` file, as today: change a theme, then **Save layouts…**. The start screen could
  remember those that were used.

### Dark slides and figures

The picture above shows the trouble with **Night**: the axes of the plot vanish, since the file has black lines and no
background. decker cannot recolor a figure and be right. Proposed: a theme may say that pictures without a background
stand on a white plate, with a check box in the panel of a picture to remove it.
In Python, the colors of the theme could be read (`pres.theme.palette`), so that a script draws the
figure for the talk.

## Why Write does not share them

- In Write, **Template** is this choice already: it gives the fonts, the margins, the headings and the numbering of a
  journal or a thesis, and shows the result at once.
- What a paper looks like is the journal's decision. A theme of colors would be lost in the export to LaTeX.
- The two hold different things: a theme has places on a slide and a background; a layout of Write has columns, running
  heads, citations. One type for both would be mostly empty fields.

What can be shared, without a shared theme:

- **The color field**, with the same few colors to choose from. In Write they would be fixed colors.
- **Pictures in Template**: the first page of the person's paper in each layout, as for themes. A separate piece of
  work: a page of a long paper costs more than a slide.
- **Slides next to a paper**: **Paper** has the paper's font, which is what most people mean by "the same style".

## In what order

| Step | What | Size | Worth it alone |
|---|---|---|---|
| 1 | Pictures of layouts, in the three places | small | **built** |
| 2 | The starting layouts say only what differs; captions take the text color | small | **built** |
| 3 | A box follows its layout when the person did not move it | small, but changes how a talk behaves | **built** |
| 4 | Colors by role: format, field, PowerPoint, Python | large | yes: the accent color works |
| 5 | **Change theme…** with four themes | medium | needs 2, 3 and 4 |
| 6 | The white plate behind figures | small | with **Night** |

## To decide

Steps 1 to 4 are being built without waiting: they correct what is there, and nobody has a talk made with decker that an
older one must open. Left to the owner:

1. **The four themes**: their names, their colors, their number. An institute's theme could be made with them as a first
   test.
2. **No themes in Write**, for the reasons above, unless the owner sees one.
