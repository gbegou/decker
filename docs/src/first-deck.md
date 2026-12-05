# Your first deck

Ten minutes from an empty window to a presented, exported talk. It assumes decker is
[installed](installation.md).

## 1. A new deck

Start decker and click **New deck**: one slide, using the deck's theme, with a title and a
body to type in (grey prompts show where). Choose **File ▸ Save as…** (Ctrl+Shift+S) and choose a folder name
such as `talk.deck`: a deck is a folder, with `deck.json` and an `assets/` folder for
pictures (see [the deck format](format.md)). From now on, **File ▸ Save** (Ctrl+S) writes it.

## 2. A footer in the theme

The theme gives slides their placeholders, background and footer, like PowerPoint's slide
master. Click **Design** in the header: the design view opens on the deck's theme. Click
**+ Text**, double-click the new box and replace its text with
`{{section}} — {{slide}} / {{slides}}`; press Escape and drag the box to the
bottom of the slide. Click **Close design view**: every slide of the theme shows the footer.
For other arrangements (a title slide, two columns), right-click the theme in the design view
and pick a **new layout**, then choose it in the Slide tab's **Layout** selector (or
right-click the thumbnail, **Layout ▸**). See [Themes and layouts](layouts.md) and
[Variables](variables.md).

## 3. Bullets and a formula

Right-click the slide's thumbnail and choose **New slide after**: the new slide starts from the same layout (here the theme), with a title and a body placeholder.
Double-click the title, type `Waves in a tank`, press Escape. Double-click the body and type:

```text
Waves travel at speed $c = sqrt(g h)$ in shallow water
Deep water: $omega^2 = g k$
```

Each line is a bullet. Typed between dollars, a formula is typeset as you leave it; Alt+=
types the dollars for you. To edit a formula again, move the caret into it: it shows as its
source. See [Text](text.md#formulas-in-text).

## 4. A picture and a figure

Drag an image file from your file manager onto the slide; it lands where you drop it. Drag
its corner to resize it; edges snap to the slide and to the other elements.

Click **+ Figure** for a plot drawn by Typst. The side panel shows its source; change the
points, and the figure follows. See [Formulas and figures](formulas.md).

## 5. Sections

Right-click the space below the thumbnails and choose **New section**; name it `Theory`.
The section starts with a new slide. Right-click the first thumbnail and choose **New plan
slide after**: a slide listing the sections, the current one highlighted, kept up to date. See
[Slides and sections](slides.md).

## 6. Build steps

Select the figure, open the side panel's **Animations** tab and click **Appear on click**:
the figure now appears on click 1. The slide still shows everything (**All**); **◀ ▶** under
it show the slide at each click. See
[Build steps](steps.md).

## 7. Notes

Under the slide, the **Notes** field holds what to say, shown in
the presenter view and, if you want, in the PDF handout.

## 8. Present

Click **Present**. With a projector plugged in, the slides go fullscreen there and the
presenter view (current and next slide, notes, timer) stays on your screen; with one screen,
the slides fill it. Space or a click goes forward, Backspace back, B blacks out, Esc ends. See
[Presenting with decker](presenting.md).

## 9. Share it

**File ▸ Export PDF…** writes a PDF with bookmarks per section, selectable text and, if you want,
one page per click or a handout with notes. **File ▸ Export PowerPoint…** writes a PowerPoint file for
colleagues who need one. See [Exporting](export.md).
