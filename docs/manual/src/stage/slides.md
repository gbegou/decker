# Slides

![The window of decker Stage](../images/stage-window.png)

## Adding and moving

- **Ctrl+Shift+N**, or **Add slide** at the bottom of the strip: a new slide after this one, with the same
  layout; after a title slide, with the layout of an ordinary slide. The cursor is in its title.
- **Page Down** and **Page Up** go from slide to slide; the arrows too, when nothing is selected.
- Drag a slide in the strip to move it.
- The **⋯** button of a slide has the rest: duplicate, delete, a new slide with a layout you choose.

The **Slide** menu also makes whole slides: **New outline slide** (your sections, the current one
standing out), **New bibliography slide** (the entries you cite).

The title typed on the first slide is also the title of the presentation, which the footers show, until you give it another
in the panel.

## Text

Type: the letters go to the title, or to the box you selected. **Tab** goes from the title to the next placeholder
of the slide, **Shift+Tab** back, and **Escape** ends the typing. A double click on a text writes in it where you
clicked.

**Ctrl+B**, **Ctrl+I** and the Format menu work as in decker Write. **Tab** makes a point one level deeper, if
the paragraph has a bullet. The panel sets the bullet, the size, the alignment. **Shrink to fit** makes long text smaller rather
than let it run out of its box.

For a numbered list, choose **Numbers** in the panel: 1. 2. 3., a) b) c), and others. Each point counts on from the one
before it, at its own level. To start elsewhere than at 1, type the **First number** of the point.

Arabic and Hebrew are written from the right: the first letter of a paragraph says which way it goes. When a paragraph in Arabic starts
with a name or a number, set its **Text direction** in the panel. A table has **Right-to-left columns**: its first column is then at the right.

The Format menu has the same styles as decker Write, with the same keys: superscript, highlight, color, links.

### A formula or a citation inside a text

As in decker Write: **Ctrl+M** puts a formula at the cursor and opens its field, and **@** offers the entries and the
acronyms of the presentation. Paste BibTeX, drop a `.bib` file on the slide or choose **Insert, Entries from .bib file…** to have entries to cite.

## Sections

**Slide, New section** adds a slide that starts one: type its title, which names the section too. To start a section
at a slide you have, write a name in **Section name**, in its panel. The strip shows the sections, and an outline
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
status bar may say "Slide 1 of 4" and "5 slides, 4 in talk": five in the file, four in the talk.

## The title of the presentation

With nothing selected on the slide, the end of the panel has the **Title** and the **Date** of the presentation, for
the footers, the PDF and PowerPoint. A new presentation is called by the name of its file.

## Speaker notes

Write under the slide what you will say. [decker Talk](../talk/presenting.md) shows it to you.

## Finding

**Ctrl+F** finds and replaces words, on the slides and in the speaker notes. All of them are
marked on the slide shown and in its notes. **Enter** goes to the next place, **Shift+Enter** to the one before. **Replace all** is one step to undo.

## Comments

**View, Changes and comments** opens a panel where you or a co-author can leave comments on a slide or on an
element. A mark shows where each comment is, on the element or beside the slide: click it to see the comment in the
panel. It is not in the PDF, nor when you present.

## Versions

A version is the presentation as it was at one moment. **File, Versions** opens the panel: say what
changed, and click **Save version**.

- **Compare** lists the slides added, removed, changed or moved since that version, each with its page
  before and after. **After** chooses a later version in place of the current state.
- **Restore** returns the presentation to that version. The current state is saved as a version first.
