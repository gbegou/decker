# Themes and pictures of layouts

**A proposal, being built in the order below** (December 2026). It answers P12 of the
[second audit of use](../audits/2026-12-use-2.md): layouts are chosen by their names, without a picture, and there is
one theme. [What is left to the owner](#to-decide) is at the end. How layouts and themes work today is in
[Slides](stage.md).

In short:

1. **Show each layout as a picture**, where layouts are edited and where a slide takes one. Small, and useful at once.
2. **Make a theme something one can change.** It was not: the colors of the starting theme were written in each
   layout and each shape. This comes before any second theme.
3. **Then offer four themes**, shown on the person's own slides.
4. **Write does not get themes.** Its **Base layout** is that choice already.

## Pictures of layouts

**Built** (step 1). In **Layouts and themes** each layout shows its page, and the theme its colors; **Layout** in the panel
of a slide opens the same pictures, and so does **New slide** in the menu of a slide. They are in
[the manual](../../manual/src/stage/layouts.md#choosing-a-layout-for-a-slide); how they are made is in
[Slides](stage.md#slides-and-layouts-from-another-presentation).

- **What a picture shows**: the page of a slide that uses the layout, with "Title", "First point"… in its places, in
  their font, size and color. An empty page would not tell "Title only" from "Blank".
- **For the keyboard and a screen reader**, the list is a list of names: the picture is decoration.

## What a theme is

A theme is what one changes to give the same slides another appearance: fonts, colors, background, the marks on every
slide. The content stays, and so does the layout of each slide.

The model has this (`Theme`, `Layout::resolved`), and **Apply layouts…** replaces a theme by that of another file.
Four things stopped it from working. They are corrected (steps 2 to 4):

| What happened | Why | What to do |
|---|---|---|
| In a new presentation, change **Accent color** of the theme: only the header of a table changes. The bar of the title slide, the rule under titles and the section slides stay blue | The starting theme wrote the color itself in each layout and shape (`starter.rs`) | **Built**: [colors by role](#colors-by-role) |
| Change **Text size** of the theme: nothing changed in the talk that was tried | Each layout repeated the size, the weight and the color of its title and text, though they are those of the theme | **Built.** The starting layouts, and those that are added, say only what differs; so do the places of the theme's titles and texts. In the panel of a layout, **Reset to theme** takes back what it changed |
| Apply a theme whose titles are elsewhere: the titles of the slides stayed where they were | Each text box keeps a rectangle of its own; only **Layout** in the panel of a slide moved it | **Built.** A box still at the place its old layout gave it moves to the new one. A box the person moved stays, and **Reset to layout** puts it back |
| On a dark background, the caption of a picture was black, and so are the axes of a figure with no background | A caption did not take the text color of the theme. The figure is a file, with colors of its own | **Built.** The caption takes the color of the text; a figure stands on a white plate: see [Dark slides](#dark-slides-and-figures) |

The first two rows were seen in the app, the third read in the code (`apply_design`), the fourth seen on slides drawn
for this page.

### Colors by role

**Built** (step 4). A color in a slide, a layout or a theme is either a fixed color or **one of the theme's**:

```toml
[themes.style]
color = "#1c2130"          # the role "text"
accent = "#1f4e8c"
quiet = "#565e70"
palette = ["#1b7a74", "#bf730c", "#b3322c", "#694e9e"]

[[themes.elements]]
type = "shape"
fill = "accent"
```

- **The roles**: `text`, `background`, `accent`, `quiet` (the foot, a subtitle), and `color1` to `color5` of the palette:
  as many as PowerPoint has. In a text: `[tide]{color="accent"}`.
- **What a role is**: what the layout of the slide says, else its theme, else black on white with decker's blue. A role the
  palette is too short for is the accent, so that no word disappears when the theme changes. `background` is always that of the
  theme, so that a title in `background` is read on a slide filled with the accent.
- **What gives the roles** (the colors of a theme, and of a layout that changes them) is always a fixed color. Everything
  else can be a role: text and highlight, fill and outline, cells, formulas, outlines, builds, the background of a slide or a
  layout.
- **In the window**, a color field shows the theme's colors as small squares, then **Other color**. A new shape has the
  accent. The panel of a theme has **Quiet color** and **Other colors**; only the last color can be removed, since taking
  another would give its slides the next one.
- **Lighter and darker**: `accent+40` is the accent 40 % lighter, `accent-25` is 25 % darker, as PowerPoint counts them. A
  PowerPoint file brings them, and they follow the theme as the others do. decker does not offer to make one: the color
  field shows the one in use beside the squares of the theme.
- A word colored with a role follows the theme. A word given a fixed color keeps it, the same color included.
- **The header of a table** is white on the accent; where that cannot be read, as on the light accent of a dark theme,
  the background or the text of the theme, whichever is read best.
- **PowerPoint** has the same idea, and the roles go both ways: see [Formats](formats.md).
- **Python** takes the names where it takes a color: `formula.color_at(3, "accent")`.
- **An assistant** (MCP) gives them by name too: `edit_presentation` says which there are.
- **Files written so far go on opening**: a fixed color stays valid. A presentation with roles starts with `format = 3`, the
  [format number](files.md), in a folder as in a `.dks` file. A decker that knows the line, and not the number, says "saved by a
  newer version". Gradients, what is seen through, numbered lists, the looks of the levels of a list, a sign or a direction of one paragraph (`mark`, `rtl`), a table that starts at the right (`rtl`) and the heights of the rows of a table (`heights`) ask for `format = 4`. Dashed lines (`dash`), the spaces of a paragraph or a placeholder (`space_before`, `space_after`, `line_spacing`) and a handout that counts its own slides (`slide_numbers`) ask for `format = 5`. A list of symbols (`type = "symbols"`) asks for `format = 6`, and nothing else does. The versions before this line say that they do not know the field `format`.
- **decker Write** has no theme: a color of one, in a text brought from slides, is no color there.

In the code: `decker_text::Paint` (a color or a `Role`), and `decker_slides::Colors`, which says what each role is on the slides of
a layout. The typesetter puts the colors in the place of the roles before it draws a slide (`Slide::painted`), so nothing after it
knows them. The window does the same for its color fields in `slides/colors.ts`.

## Gradients

A gradient is written as a color is: `fill = "accent to #ffffff at 90"`, colors (each fixed or a role) and an angle in degrees,
0 to the right and 90 down (`decker_text::Blend`). It has two to six colors, at the same distance from each other unless a place is
said: `"accent to text 30% to #ffffff at 0"`. One in circles names its center in percent of the width and of the height, which
can be outside: `"#ffffff to accent around 50 -80"`; it ends at the farthest corner. It is allowed wherever a color is, so that no field has two forms. It is drawn
where something is filled: a shape, a text box, the background of a slide, a layout or a theme. A place that takes one color, such as
a word, a line or the choice between white and black text, takes the color in the middle (`Colors::color`).

## What is seen through

`accent/40` is the accent of which 40 % is seen (`decker_text::Clear`), wherever a color is, also in a gradient. A picture has
`opacity = 0.4`. The windows say the other share, **Transparency**, as PowerPoint does. Where decker chooses a color
by itself (the text that is read on a background) it takes the full color. A fill that hides less than half of what is under it is
no ground for a text (`Paint::hides`).

Typst draws colors with a transparency but not pictures: `slides.typ` puts such a picture in an SVG that draws it so. It cannot do it
for a page of a PDF, which is drawn in full. PDF/A-1 allows no transparency: that PDF is refused, with the reason.

## The levels of a list

A placeholder says how the points of its lists look: `mark`, the sign of the first level, and `levels`, from the second one on, each
with its `size`, `color` and `mark`. A level not in it looks as the first, with the usual sign of its level (•, –, ◦); a paragraph with a
size of its own keeps it. An empty `mark` leaves the room of the sign and draws none.

## The themes to offer

![Four themes on the slides of one talk](images/themes-themes.png)

The picture is made with the real program: one talk, whose theme alone changes. **Night** and **Banner** also change a layout
or two, so a theme is offered with its layouts, as in a `.dkl` file: the slides that start a section would dazzle in the light accent
of **Night**, and the opening slide of **Banner** is in the color of the band.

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

### Dark slides and text

**Built.** A theme is made for one background, and a slide or a layout may have another. A text is lost under a contrast of 2 to 1
with what is behind it; it is then white or black, whichever is read better (`decker-slides/src/look.rs`):

- the text with no color of its own;
- the texts **the theme or the layout** colors, as a blue title or the foot, when their color is read on the background it was chosen
  for. A white title on a white theme is left alone: it was made for a band that the theme draws. So is a text that stands on something filled.
- A color a person gave to words of a slide is never changed.

PowerPoint gets the same colors, both ways.

### Dark slides and figures

**Built** (step 6). A plot saved without a background has black axes, which vanish on a dark slide. decker cannot recolor a
figure and be right, so on a dark slide a picture stands on a white plate (the last slide of **Night**, above):

- **When**: the slide is dark when white is read on its background better than black is. The background is that of the slide, else of its
  layout, else of its theme.
- **The choice of the person** is the check box **White background** in the panel of the picture. It is `plate = true` or
  `plate = false` in the file; with neither, the picture follows the slide, so another theme needs no work.
- **Not on a layout or a theme**: a logo there was chosen for its background. Its check box is off until one checks it.
- A picture with its own background gets a plate too, which is not seen behind it.
- **PowerPoint** has the same plate, as the fill of the picture, both ways.

In Python, the colors of the theme could be read, so that a script draws the figure for the talk.

## Why Write does not share them

- In Write, **Base layout** is this choice already: it gives the fonts, the margins, the headings and the numbering of a
  journal or a thesis, and shows the result at once.
- What a paper looks like is the journal's decision. A theme of colors would be lost in the export to LaTeX.
- The two hold different things: a theme has places on a slide and a background; a layout of Write has columns, running
  heads, citations. One type for both would be mostly empty fields.

What can be shared, without a shared theme:

- **The color field**, with the same few colors to choose from. In Write they would be fixed colors.
- **Pictures in Base layout**: the first page of the person's paper in each layout, as for themes. A separate piece of
  work: a page of a long paper costs more than a slide.
- **Slides next to a paper**: **Paper** has the paper's font, which is what most people mean by "the same style".

## In what order

| Step | What | Size | Worth it alone |
|---|---|---|---|
| 1 | Pictures of layouts, in the three places | small | **built** |
| 2 | The starting layouts say only what differs; captions take the text color | small | **built** |
| 3 | A box follows its layout when the person did not move it | small, but changes how a talk behaves | **built** |
| 4 | Colors by role: format, field, PowerPoint, Python | large | **built** |
| 5 | **Change theme…** with four themes | medium | needs 2, 3 and 4 |
| 6 | The white plate behind figures | small | **built** |

## To decide

Steps 1 to 4 and 6 are built. Step 5 waits for the owner:

1. **The four themes**: their names, their colors, their number. The picture above is a first draft.
2. **No themes in Write**, for the reasons above, unless the owner sees one.
