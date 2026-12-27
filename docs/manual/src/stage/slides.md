# Slides

![The decker Stage window](../images/stage-window.png)

## Adding and moving slides

- To add a slide, press **Ctrl+Shift+N** or click **Add slide** under the slide strip. The new slide comes after the
  current one and has the same layout (after a title slide, you get an ordinary one). Start typing: the cursor is
  already in the title.
- To go from slide to slide, press **Page Down** and **Page Up**. If nothing is selected, the arrow keys work
  too.
- To move a slide, drag it in the strip.
- To duplicate or delete a slide, or add one with a different layout, click its **⋯** button.

decker can also make some slides for you. In the **Slide** menu, **New outline slide** lists your sections with the current
one highlighted, and **New bibliography slide** lists the entries you cite.

## Text

Start typing, and the text goes into the title or the box you've selected. **Tab** takes you from the title to the slide's
next placeholder, and **Shift+Tab** goes back. **Escape** stops typing. To edit existing text, double-click where you
want the cursor.

**Ctrl+B**, **Ctrl+I** and the Format menu work as in decker Write, with the same shortcuts for superscript, highlight,
color and links. In a paragraph with a bullet, **Tab** moves it one level in.

You set the bullets, the size and the alignment in the panel. If your text is too long for its box, turn on **Shrink to
fit** to make it smaller.

For a numbered list, choose **Numbers** in the panel: 1. 2. 3., a) b) c) and so on. Numbers follow on from the paragraph
above at the same level. To start from something other than 1, change the **First number**.

Arabic and Hebrew run from right to left. decker decides from the paragraph's first letter, so if an Arabic paragraph
starts with a Latin name or a number, set its **Text direction** in the panel. For tables, there's **Right-to-left
columns**, which puts the first column on the right.

### A formula or a citation in your text

This works as in decker Write: **Ctrl+M** adds a formula at the cursor, and **@** lists your entries and acronyms. To add
entries, paste BibTeX, drop a `.bib` file on the slide, or choose **Insert, Entries from .bib file…**.

## Sections

Choose **Slide, New section** to add a slide that opens a section. The title you type there also names the section. To
start a section at a slide you already have, fill in **Section name** in the slide's panel.

You'll see the sections in the strip, where the small triangles fold and unfold them, and on your outline slides.

## Who sees a slide

Set the **Visibility** in the panel or from the **⋯** button:

| | In the talk | In the handout | Mark in the strip |
|---|---|---|---|
| Talk and handout | yes | yes | |
| Talk only | yes | no | T |
| Handout only | no | yes | H |
| Draft | no | no | D |

**Handout only** is handy for backup slides you want ready for questions. Slide numbers count what your audience sees, so
the status bar may say "Slide 1 of 4" and "5 slides, 4 in talk": you have five slides in the file and show
four of them.

## The presentation title

What you type as the title on your first slide also becomes the presentation's title, which appears in the footers, the
PDF and PowerPoint. To use a different one, click an empty part of the slide and scroll down the panel to **Title**. The
**Date** is there too. Until you type a title, decker uses the file name.

## Speaker notes

Type what you want to say in the space under the slide. [decker Talk](../talk/presenting.md) shows it to you while you
present.

## Finding

**Ctrl+F** finds and replaces text on your slides and in your speaker notes, and marks every match on the current
slide. **Enter** goes to the next match and **Shift+Enter** to the previous one. If **Replace all** changes too much,
a single undo reverses it.

## Comments

You or a co-author can comment on a slide or on a single element: open **View, Changes and comments**. A mark
shows where each comment belongs. Click the mark to read it in the panel. Comments don't appear in the PDF or when you
present.

## Versions

Save a version when you reach a point you may want to come back to. Open the panel with **File, Versions**, describe the
version if you like, and click **Save version**.

- **Compare** lists the slides you've added, deleted, changed or moved since then, and shows each one before and after.
  To compare with a later version instead of the slides as they are now, choose it under **After**.
- **Restore** brings that version back. decker saves what you have now as a version first.
