# Layouts and themes

A **theme** is the look of the whole talk: fonts, colours, background, a logo, a footer. A **layout** is a kind of
slide made on that theme: "Title slide", "Title and content". Change one, and every slide that uses it follows.

**Slide, Edit layouts and themes** shows them in place of the slides. Choose it again to come back.

![Editing a layout](../images/stage-layouts.png)

- What you put on a **theme** or a **layout** (a logo, a line, a text) shows on all its slides, behind what is on
  them.
- The dashed boxes are **places**: where the title and the text of a slide go. Drag them; the slides follow. **+
  Title**, **+ Subtitle** and **+ Text** add one.
- The **variables** are filled in on each slide: `{{slide}}` is its number, `{{section}}` its section.
- Under **Look**: font, size, colours, background.

A new presentation is in **Fira Sans**, a font made to be read on a screen, and its formulas in Fira Math. To
change it, click a theme in this view and choose another **Font**: the list has those that come with decker and those
of the `fonts` folder of the presentation.

**New layout** and **New theme** start another. To change the layout of a slide, use the list at the top of its
panel.

## Sharing a look

**Slide, Save layouts as a file…** writes a `.dkl` file: the look of your laboratory, without slides.
**Take layouts from a file…** gives that look to the open presentation; it also reads any other presentation, so
you can take the look of a colleague's talk.

On the start screen, **New from layouts…** begins a talk with such a file. Opening a `.dkl` with **Open…** does
not work: it holds no slides.
