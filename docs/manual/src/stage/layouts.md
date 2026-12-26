# Layouts and themes

A **theme** is the formatting of the whole talk: fonts, colors, background, a logo, a footer. A **layout** is a kind of
slide made on that theme: "Title slide", "Title and content". Change one, and every slide that uses it follows.

**Slide, Edit layouts and themes** shows them in place of the slides.
**Return to slides**, above the list, or **Esc** comes back.

![Editing a layout](../images/stage-layouts.png)

- What you put on a **theme** or a **layout** (a logo, a line, a text) shows on all its slides, behind what is on
  them.
- The dashed boxes are **placeholders**: where the title and the text of a slide go. Their places are
  set in the panel, under **Placeholders**. The slides follow, except for a text you moved yourself.
  **+ Title**, **+ Subtitle** and **+ Text** add one.
- A layout starts with the formatting and the places of its theme. What you set in the layout itself is its own from then on;
  **Reset to theme**, in a placeholder, takes it back.
- The **variables** are filled in on each slide: `{{slide}}` is its number, `{{section}}` its section.
- Under **Style**: font, size, colors, background. The **Text size** of the theme is that of the texts and the
  formulas; tables are a quarter smaller; a title has its own, under **Placeholders**.
- Also under **Placeholders**, for lists: the **Bullet sign** (`▪`, `→`…), and the size and the sign of the second level.

## The colors of the theme

A theme has a few colors: **Text color**, **Accent color**, **Quiet color** (the foot, a subtitle), **Background**, and up to
five **Other colors**. Wherever you choose a color, on a slide or in a layout, they come first, as small squares:

![The colors of the theme in the panel of a shape](../images/stage-colors.png)

- What has one of these colors **follows the theme**: change the accent, and the shapes, the titles of sections and the
  headers of tables change with it.
- A PowerPoint file may bring one made lighter or darker: it follows the theme too, and is shown after the squares while
  it is used.
- A color taken with **Other color**, after the squares, stays as you chose it.
- On a slide with a background of its own, a text of the theme that would be lost there is white or black. The color
  you give to words yourself stays.
- They are also the colors of the theme in PowerPoint, in a file you export or import.

## The font

A new presentation is in **Fira Sans**, a font made to be read on a screen, and its formulas in Fira Math. To
change it, click a theme among the layouts and themes and choose another **Font**: the list has those that come with decker and those
of the `fonts` folder of the presentation.

**New layout** and **New theme** start another.

## The layout of a slide

**Layout**, at the top of the panel of a slide, shows the layouts as pictures: click one. With the keyboard, the arrows go
from one to the next, and the first letter of a name goes to it. The texts of the slide go to their places in the new
layout; one you moved yourself stays. **Reset to layout**, under **Layout**, puts them all back.

![The layout of a slide, chosen among pictures](../images/stage-layout-choice.png)

The menu of a slide (its **⋯** button) shows the same pictures, under **New slide**.

## Sharing layouts

**Slide, Save layouts…** writes a `.dkl` file: the layouts of your laboratory, without slides.
**Apply layouts…** applies them to the open presentation; it also reads any other presentation, so
you can use the layouts of a colleague's talk. The slides keep their content, and their texts go to the places of the new
layouts, except for those you moved.

On the start screen, **New from layouts…** begins a talk with such a file. So does opening a
`.dkl` with **Open…**.
