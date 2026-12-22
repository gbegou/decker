# Slides

![The window of decker Stage](../images/stage-window.png)

## Adding and moving

- **Ctrl+Shift+N**, or **Add a slide** at the bottom of the strip: a new slide after this one, with the same
  layout.
- Drag a slide in the strip to move it.
- The **⋯** button of a slide has the rest: duplicate, delete, a new slide with a layout you choose.

The **Slide** menu also makes whole slides: **New plan slide** (your sections, the current one
standing out), **New references slide** (the works you cite).

## Text

Double-click a text to write in it, press **Escape** when done. A new slide has places for a title and a text
that show nothing until you type: double-click there.

**Ctrl+B**, **Ctrl+I** and the Format menu work as in decker Write. **Tab** makes a point one level deeper, if
the paragraph has a bullet. The panel sets the bullet, the size, the alignment. **Text shrinks to fit** makes long text smaller rather
than let it run out of its box.

### A formula or a citation inside a text

A formula of its own is easy: **Insert, Formula**. Inside a sentence, a formula or a citation cannot be typed on the
slide yet: `$x^2$` and `@key` stay as typed. Write them in the source:

1. **View, Source** (Ctrl+Alt+S) shows the presentation as text.
2. Find your sentence. Each paragraph is a line such as `text = "It slows down"`.
3. Write the formula between dollar signs and the citation between square brackets:
   `text = "It slows down as $amplitude^2$ [@nelson1986]"`.

The slide goes out of sight while you edit the source: click it in the strip to see it again.

## Sections

Write a name in **Starts a section named**, in the panel of a slide. The strip shows the sections, and a plan
slide lists them. A click on the small triangle folds a section.

## Who sees a slide

**Visibility**, in the panel or with **⋯**:

| | In the talk | In the handout | Mark in the strip |
|---|---|---|---|
| Talk and handout | yes | yes | |
| Talk only | yes | no | T |
| Handout only | no | yes | H |
| Draft | no | no | D |

Keep the details for questions as **Handout only**. The slides are numbered as the audience counts them, so the
status bar may say "5 slides · Slide 1 of 4": five in the file, four in the talk.

## Notes

Write under the slide what you will say. [decker Talk](../talk/presenting.md) shows it to you.

## Comments

**View, Changes and comments** opens a panel where you or a co-author can leave comments on a slide or on an
element.
