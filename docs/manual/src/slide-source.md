# Slides in the source

Everything you do in decker Stage ends up in `presentation.toml`, a text file in [TOML](https://toml.io). You can edit it in
decker, with **View, Source** (Ctrl+Alt+S), or in any text editor if you keep your talk as a
[folder](files.md#a-folder-instead-of-a-file). [Python](python.md) and [assistants](assistant.md) use the same names.

You rarely need this page to make slides. It helps when you want to change many slides at once, or write some with a program.
If you're not sure how to write something, do it on the slide and look at the source.

## A whole talk

```toml
format = 5
title = "Tides"
date = "2027-01-15"
bibliography = ["references.bib"]
width = 960.0
height = 540.0

[[authors]]
name = "Ana Lopes"

[[slides]]
section = "The moon"
notes = "Ask who has seen a spring tide."

[[slides.elements]]
type = "text"
rect = [58.0, 27.0, 844.0, 81.0]

[[slides.elements.paragraphs]]
text = "Why the sea *rises*"
size = 40.0

[[slides.elements]]
type = "formula"
rect = [58.0, 200.0, 844.0, 100.0]
source = "F = G (m_1 m_2) / r^2"
```

- `[[slides]]` starts a slide, and `[[slides.elements]]` starts an element on the slide above it. Elements further down in the
  file are in front of the others.
- `rect` is `[x, y, width, height]`, in points, from the slide's top left corner.
- A text is Markdown, on one line, as in [a document](source.md#text): `**bold**`, `$E = m c^2$`, `[@knuth1984]`.
- Leave out what you don't need. decker leaves out anything that has its usual value.
- If a number can't be used, decker opens the talk anyway, uses the usual value and tells you in **Problems**.
- If you type a field decker doesn't know, such as `colour`, nothing changes on your slides. decker keeps the field in the file
  and names it in **Problems**, in case it's a typo.

## The talk itself

These come first, before any `[[…]]`.

| Field | What it's for |
|---|---|
| `format` | The file format. decker writes it; leave it alone. |
| `title`, `date`, `abstract`, `keywords` | What the title slide and the PDF say. |
| `language` | Your slides' language, such as `"fr"` or `"en-GB"`. |
| `affiliations` | The authors' institutions, as a list. |
| `width`, `height` | The [slide size](#slide-size), in points. |
| `bibliography`, `citation_style` | Your `.bib` files, and the style for citations. |
| `preamble` | Typst code that runs before your formulas and drawings, such as `"#let depth = $h$"`. |
| `slide_numbers` | `"each"` if the talk and the handout each count their own slides. |
| `pdf_slides` | What a page is when you choose **Export as PDF…**: `"clicks"`, `"notes"`, `"sheets-4"`, `"sheets-4-lines"`. Leave it out for a page per slide. |
| `pdf_standard` | The PDF standard, such as `"a-2b"` or `"ua-1"`. |
| `track_changes`, `hide_authors` | `true` to track your changes, or to leave the authors out. |
| `file` | Your changes to the PDF [metadata](write/export.md#pdf-options): `title`, `authors`, `subject`, `keywords`, `date`, or `anonymous = true` for none at all. |

Each edition of your own is a table under `editions`, with a name and the tags it shows:

```toml
[editions.short]
name = "Short version"
shows = ["short"]
```

Add `values = "values-short.toml"` if this edition prints other [named values](write/values.md#make-a-variant).

Each author is an `[[authors]]` table with `name`, `email`, `orcid`, `corresponding`, and `affiliations`: `[1, 2]` means
the first and second institution in your list. Each `[[pictures]]` table holds the [caption and credit](stage/elements.md#captions-and-credits)
for one picture: `file`, `caption`, `credit`, `license`, `link`.

Comments and tracked changes are at the end, under `[[comments]]` and `[[proposals]]`. Work on those in decker.

### Slide size

New slides are 960 by 540 points, which is 16:9. An imported PowerPoint file keeps its own size.

It's easier to [change the size in the panel](stage/slides.md#slide-size), because decker then scales what's on your slides too. If
you change `width` and `height` here, elements stay where they are: a layout made for 16:9 sticks out on the right in 4:3.

## Slides

| Field | What it's for |
|---|---|
| `name` | The name in lists, if you don't want the slide's title there. |
| `layout` | The layout's name. |
| `section`, `subsection` | The section or subsection that starts at this slide. |
| `background` | A [color](#colors). |
| `only` | What the panel calls **Show in**: the [editions](editions.md#slides) the slide is in, by their tags: `["talk"]`, `["handout"]`, `["draft"]`, or your own, such as `["short"]`. Without it, the slide is in all of them. |
| `transition`, `transition_duration` | `"Fade"` or `"Push"`, and how many seconds it takes. |
| `notes` | Your speaker notes, in Markdown. Leave an empty line between two paragraphs, as in a document: put the text between `"""` to write several lines. |

## Elements

`type` says what the element is, and each type has its own fields. All of them can have these:

| Field | What it's for |
|---|---|
| `name` | Its name in the elements list. |
| `rect`, `rotation` | Where it is, and how far it's turned clockwise, in degrees. |
| `steps`, `reveal` | Its [builds](#builds). |
| `locked`, `hidden` | `true` to keep it from moving, or to leave it off the slide. |
| `language` | Its language, if it isn't the talk's. |

### Text

```toml
[[slides.elements]]
type = "text"
placeholder = "body"

[[slides.elements.paragraphs]]
text = "The speed is $u = sqrt(g h)$ [@lamb1932]."
bullet = 0

[[slides.elements.paragraphs]]
text = "In **shallow** water only"
bullet = 1
```

| Field | What it's for |
|---|---|
| `paragraphs` | The text, one table per paragraph. |
| `placeholder` | The layout's placeholder this text fills, such as `"title"` or `"body"`. It gives the text its look, and its place if you leave out `rect`. |
| `vertical` | `"Top"`, `"Middle"` or `"Bottom"`. |
| `shrink` | `true` to make the letters smaller when the text doesn't fit. |
| `no_wrap` | `true` for **No line wrap**: a long line goes past the side. |
| `not_bold` | `true` if the placeholder is bold and this text isn't. |
| `fill`, `stroke` | The [color](#colors) inside, and the [line](#lines) around it. |

A paragraph can have:

| Field | What it's for |
|---|---|
| `text` | The words, in Markdown. |
| `align` | `"Left"`, `"Center"` or `"Right"`. |
| `bullet` | A list level: `0` for a point, `1` for a point under it, and so on. |
| `mark` | Another sign for that point, such as `"→"`. |
| `numbers`, `start` | Numbers in place of the bullet: `"1."`, `"a)"` or `"(i)"`. `start = 3` starts at 3. Keep `bullet` for the level. |
| `size`, `font` | The letters' size in points, and their font. |
| `space_before`, `space_after`, `line_spacing` | Space above and below, in points. Lines are `1.0` apart unless you say otherwise. |
| `rtl` | `true` if it's written from right to left. decker can usually tell. |
| `click` | The click it appears at, if the box is revealed `"paragraphs"` by paragraph. |

### Formulas and Typst

`type = "formula"` has a formula in [Typst's math](write/formulas.md) as its `source`, with `size`, `color`, and `alt` for the
words a screen reader should say.

`type = "typst"` has any Typst code as its `source`. [Charts](stage/elements.md#charts) are written this way too. The code can use the theme's
colors: `theme.accent`.

### Pictures and videos

```toml
[[slides.elements]]
type = "picture"
rect = [58.0, 130.0, 300.0, 220.0]
source = "tank.png"
alt = "A glass tank with a wave in it"
mask = "rounded"
radius = 0.1
```

| Field | What it's for |
|---|---|
| `source` | The file, in your talk's folder. |
| `alt`, `caption` | Its alt text, and a caption to print under it. |
| `credit` | Where to print its credit: `"under"`, `"corner"` or `"footer"`. |
| `crop` | How many points to cut on each side: `[left, bottom, right, top]`. |
| `mask` | `"ellipse"`, `"rounded"` with a `radius` (`0.5` at most), or `"path"` with a `path`. |
| `flip_horizontal`, `flip_vertical` | `true` to mirror it. |
| `opacity` | From `0.0`, invisible, to `1.0`. |
| `plate` | `true` or `false` to have a white background or not. decker decides if you leave it out. |

A `"video"` has a `source`, a `poster` picture to show before it plays, and `play = "OnClick"` if it shouldn't start by itself.
`looping = true` plays it again and again, and `sound = true` turns its sound on. decker fills in the `duration`.

### Shapes

```toml
[[slides.elements]]
type = "shape"
shape = "Ellipse"
rect = [400.0, 320.0, 160.0, 80.0]
fill = "accent/20"
stroke = { color = "accent", width = 2.0, dash = "dashed" }
paragraphs = [{ text = "Crest", align = "Center" }]
```

`shape` is `"Rectangle"`, `"Ellipse"`, `"Line"`, `"Arrow"` or `"Path"`. Shapes take the same text fields as a text box, except
`placeholder` and `not_bold`. They also have:

| Field | What it's for |
|---|---|
| `flip` | `true` for a line that goes up, from the bottom left corner. |
| `reverse` | `true` to put the arrowhead at the start. |
| `heads` | `"both"` for two arrowheads. A path can also have `"start"` or `"end"`. |
| `path`, `closed` | The points along a path, and `true` to join the last one to the first. |
| `area` | Where the text goes inside the shape, such as `[0.1, 0.1, 0.8, 0.8]`. |

Every other shape, a star for instance, is a path. Each point is `{ point = [0.5, 0.0] }`, from `0.0` to `1.0` across the shape. For a curve,
add the handles `before` and `after`, measured from the point.

### Tables

```toml
[[slides.elements]]
type = "table"
rect = [400.0, 130.0, 500.0, 150.0]
header_rows = 1
columns = [{ align = "Left" }, { align = "Right", width = 0.4 }]
rows = [["Depth", "Speed"], ["1 m", "3.1 m/s"], ["10 m", "9.9 m/s"]]
fills = [{ row = 2, column = 1, color = "#fff3b0" }]
```

| Field | What it's for |
|---|---|
| `rows` | The cells, in Markdown. |
| `columns` | How each column is aligned, and its `width` as a share of the table's. |
| `heights` | Each row's share of the height: `[0.2, 0.4, 0.4]`. |
| `header_rows` | How many rows are headers. |
| `merges` | Joined cells, as `[row, column, rows, columns]`: `[[0, 0, 1, 2]]` joins the first two cells on top. |
| `fills` | Cells with a color. Rows and columns count from 0. |
| `stroke`, `size` | The lines between cells, and the text size. |
| `rtl` | `true` to put the first column on the right. |
| `caption` | A caption to print under it. |

### Lists decker fills in

| `type` | What it shows |
|---|---|
| `"outline"` | Your sections. `highlight` colors the current one, and `subsections = false` leaves out the subsections. |
| `"references"` | The entries you cite. |
| `"credits"` | The credits for your pictures. |
| `"symbols"` | The [notations](stage/notations.md#a-list-of-symbols) your formulas use, with their meanings and units. |

You can set the `size` on all four, and the `color` on an outline.

### Groups

`type = "group"` holds its own `elements`. Inside a group, `rect` counts in shares of the group: `[0.0, 0.0, 0.5, 1.0]` is its left half.

## Colors

Wherever a color goes, you can write:

| You write | You get |
|---|---|
| `"#0b6e99"` | That color, always. |
| `"accent"` | The theme's accent. The others are `"text"`, `"background"`, `"quiet"`, and `"color1"` to `"color5"`. |
| `"accent+40"`, `"accent-25"` | The accent 40 % lighter, or 25 % darker. |
| `"accent/30"` | The accent at 30 %, so you see what's behind it. |
| `"accent to #ffffff at 90"` | A gradient, from top to bottom. The angle is in degrees; `0` goes from left to right. |
| `"accent to quiet 30% to text around 50 50"` | A gradient in circles around the middle, with a color on the way. |

### Lines

A `stroke` has a `color`, a `width` in points and, if you like, a `dash`: `"dashed"`, `"dotted"` or `"dash-dotted"`.

## Builds

Each `steps` table changes the element at a click. `at = 0` is how the slide starts.

```toml
[[slides.elements.steps]]
at = 0
opacity = 0.0

[[slides.elements.steps]]
at = 2
opacity = 1.0
duration = 0.3
```

This element is hidden first and fades in at the second click.

| Field | What it's for |
|---|---|
| `at` | The click. |
| `rect`, `rotation`, `opacity`, `fill`, `color` | What changes. Anything you leave out stays as it was. |
| `duration`, `delay` | How long it takes, and how long to wait first, in seconds. |
| `easing` | `"Linear"`, `"EaseIn"` or `"EaseOut"`. Without it, it starts and ends slowly. |
| `trigger` | `"After"` to start when the build before it ends. Without it, they start together. |
| `order` | Which build goes first, when several are on the same click. |

To show an element part by part, use `reveal`:

```toml
reveal = { by = "rows", from = 1 }
```

`by` is `"paragraphs"`, `"rows"`, `"columns"` or, for Typst code, `"steps"` with the number of `steps`. The first part comes at click `from`.

## Themes and layouts

```toml
[[themes]]
name = "Ocean"
background = "#f4f8fb"

[themes.style]
font = "Fira Sans"
color = "#1b2a3a"
accent = "#0b6e99"

[[themes.placeholders]]
name = "title"
rect = [58.0, 27.0, 844.0, 81.0]
size = 40.0
bold = true

[[layouts]]
name = "Title and content"
theme = "Ocean"
```

Themes and layouts have the same fields: `name`, `background`, `style`, `placeholders`, and `elements` to draw on every slide. A layout
also names its `theme`, and can leave out the theme's elements with `hide_theme_elements = true`. A layout only says what it changes.

- `style` has a `font`, a `size`, the theme's colors (`color`, `accent`, `quiet`), and a `palette` for `color1` to `color5`.
- A placeholder has a `name`, a `rect`, and a look for its text: `size`, `font`, `color`, `bold`, `align`, `vertical`, `space_before`,
  `space_after`, `line_spacing`.
- For lists in a placeholder, `bullets = true` makes every paragraph a point, `mark` is the first level's sign, and `levels` gives a `size`,
  `color` and `mark` for each level below.
- `prefix` goes before the slide's own text: `prefix = "{{section}}: "`.

### Variables

decker fills these in on each slide. Use them in a theme's or a layout's text:

| Variable | What you get |
|---|---|
| `{{slide}}`, `{{slides}}` | The [slide number](stage/slides.md#slide-numbers), and how many slides there are. |
| `{{section}}`, `{{subsection}}` | The section and subsection you're in. |
| `{{title}}` | This slide's title. |
| `{{presentation}}` | Your talk's title. |
| `{{date}}` | Your talk's date. |
| `{{credits}}` | The credits for this slide's pictures, if you print them in the footer. |

You can join several, with text between them: `{{section, " | ", subsection}}` gives "Tides | Causes", and "Tides" where there's no
subsection.
