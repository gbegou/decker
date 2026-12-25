# Themes and pictures of layouts

**A proposal, nothing of it is built** (December 2026). It answers P12 of the
[second audit of use](../audits/2026-12-use-2.md): layouts are chosen by their names, without a picture, and there is
one theme. The owner decides; [the questions](#to-decide) are at the end. How layouts and themes work today is in
[Slides](stage.md).

In short:

1. **Show each layout as a picture**, where layouts are edited and where a slide takes one. Small, and useful at once.
2. **Make a theme something one can change.** Today it is not: the colors of the starting theme are written in each
   layout and each shape. This comes before any second theme.
3. **Then offer four themes**, shown on the person's own slides.
4. **Write does not get themes.** Its **Template** is that choice already.

The pictures below are mock-ups: the windows are those of the app, and the slides in them were drawn by decker, from
presentations written by hand for this page. Only their arrangement in the window is made up.

## Pictures of layouts

![The list of layouts, each with its picture](images/themes-strip.png)

In **Layouts and themes**, each layout shows its page, and the theme shows its colors.

![The layout of a slide, chosen among pictures](images/themes-layout.png)

In the panel of a slide, **Layout** opens the same pictures. So does the menu of a slide, where a new slide takes a
layout.

- **What a picture shows**: the page of a slide that uses the layout, with "Title", "First point"… in its places, in
  their font, size and color. An empty page would not tell "Title only" from "Title and content".
- **How it is made**: as the page of the layout being edited is today (`SlideView::design_page`: a presentation of its
  own, so the slides are not touched), with one slide for each layout and the sample words.
- **What it costs**: from a click on a layout to its page on the screen, 40 to 84 ms were measured on the test machine
  (debug build, twelve clicks). All the layouts are one more presentation of seven slides, typeset when a list is first
  opened and when a layout or a theme changed, never while a person types.
- **For the keyboard and a screen reader**, the list stays a list of names: the picture is decoration.

## What a theme is

A theme is what one changes to give the same slides another appearance: fonts, colors, background, the marks on every
slide. The content stays, and so does the layout of each slide.

The model has this (`Theme`, `Layout::resolved`), and **Apply layouts…** replaces a theme by that of another file.
Four things stop it from working:

| What happens today | Why | What to do |
|---|---|---|
| In a new presentation, change **Accent color** of the theme: only the header of a table changes. The bar of the title slide, the rule under titles and the section slides stay blue | The starting theme writes the color itself in each layout and shape (`starter.rs`) | **Colors by role**, below |
| Change **Text size** of the theme: nothing changes in the talk that was tried | Each layout repeats the size, the weight and the color of its title and text, though they are those of the theme | The starting layouts say only what differs, as the comment in `starter.rs` already claims |
| Apply a theme whose titles are elsewhere: the titles of the slides stay where they were | Each text box keeps a rectangle of its own; only **Layout** in the panel of a slide moves it (`fit_to`) | A box still at the place its old layout gave it moves to the new one. A box the person moved stays |
| On a dark background, the caption of a picture is black, and so are the axes of a figure with no background | A caption does not take the text color of the theme. The figure is a file, with colors of its own | Fix the caption. For figures, see [Dark slides](#dark-slides-and-figures) |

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
| 1 | Pictures of layouts, in the three places | small | yes |
| 2 | The starting layouts say only what differs; captions take the text color | small | yes |
| 3 | A box follows its layout when the person did not move it | small, but changes how a talk behaves | yes |
| 4 | Colors by role: format, field, PowerPoint, Python | large | yes: the accent color works |
| 5 | **Change theme…** with four themes | medium | needs 2, 3 and 4 |
| 6 | The white plate behind figures | small | with **Night** |

## To decide

1. **Steps 1 and 2 now?** Recommended: they correct what is there and close P12's first half.
2. **When a layout changes, do the slides already made follow it?** Recommended: yes for the boxes nobody moved. Today
   none follows; PowerPoint does as proposed.
3. **Colors by role, though an older decker cannot open such a talk?** Recommended, before a second theme: without it each theme is a
   set of colors that cannot be changed.
4. **These four themes?** Names and number are open. An institute's theme could be made with them as a first test.
5. **No themes in Write?** Recommended, for the reasons above.
