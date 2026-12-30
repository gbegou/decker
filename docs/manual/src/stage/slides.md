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

If decker finds something wrong, such as a missing picture, the status bar shows a button like **3 problems**. Click it to
open the **Problems** list. The list opens by itself for the first error, but once you close it, it stays closed.

## Text

Start typing, and the text goes into the title or the box you've selected. **Tab** takes you from the title to the slide's
next placeholder, and **Shift+Tab** goes back. **Escape** stops typing. To edit existing text, double-click where you
want the cursor.

**Ctrl+B**, **Ctrl+I** and the Format menu work as in decker Write, with the same shortcuts for superscript, highlight,
color and links. In a paragraph with a bullet, **Tab** moves it one level in.

You set the bullets, the size and the alignment in the panel. If your text is too long for its box, turn on **Shrink to
fit** to make it smaller. It goes down in the same steps as in PowerPoint, with the lines a little closer together.

For a numbered list, choose **Numbers** in the panel: 1. 2. 3., a) b) c) and so on. Numbers follow on from the paragraph
above at the same level. To start from something other than 1, change the **First number**.

Arabic and Hebrew run from right to left. decker decides from the paragraph's first letter, so if an Arabic paragraph
starts with a Latin name or a number, set its **Text direction** in the panel. For tables, there's **Right-to-left
columns**, which puts the first column on the right.

### More space, or less

In the panel, under **Paragraphs**:

- **Space before** and **Space after** move a paragraph away from its neighbors, in points. If one paragraph has 6 after it
  and the next one 4 before, they're 10 points apart. Type 0 to bring them as close as two lines.
- **Line spacing** is 1 for normal lines and 1.5 for lines half as far apart again. Every font has its own normal, the
  same one PowerPoint uses: Calibri sets its lines a little farther apart than Arial.

Leave a field empty to keep what the layout says. To space out every slide in the same way, set these for the
placeholder [in the layout](layouts.md) instead.

You don't need any of this for a fraction or a sum in your text: decker makes its line taller.

### A formula or a citation in your text

This works as in decker Write: **Ctrl+M** adds a formula at the cursor, and **@** lists your entries and acronyms. To add
entries, paste BibTeX, drop a `.bib` file on the slide, or choose **Insert, Entries from .bib file…**.

A formula in a line is compact: a sum has its limits beside it. To set it as you would on a line of its own, tick
**Displayed formula** in the panel. Center the paragraph if the formula is alone in it.

You can color a formula, or only part of it. Click the formula, select the part in the panel's field, and choose a color
under **Formula color**. If nothing is selected, the whole formula takes the color. **Remove color** undoes it.

decker writes both in the formula, so you can also type them:

| You type | You get |
|---|---|
| `display(sum_i x_i)` | the sum, large, with `i` under it |
| `rho = text(fill: #theme.accent, m) / V` | `m` in the theme's accent |
| `text(fill: #rgb("#c0392b"), x + 1)` | `x + 1` in a color of your own |

A theme color changes when you change the theme. The others you can type are `#theme.text`, `#theme.background`,
`#theme.quiet`, and `#theme.color1` to `#theme.color5`.

## Sections

Choose **Slide, New section** to add a slide that opens a section. The title you type there also names the section. To
start a section at a slide you already have, fill in **Section name** in the slide's panel.

You'll see the sections in the strip, where the small triangles fold and unfold them, and on your outline slides.

## Who sees a slide

Set **Show in** in the panel, or choose from the **⋯** button:

| | In the talk | In the handout | Mark in the strip |
|---|---|---|---|
| Talk and handout | yes | yes | |
| Talk only | yes | no | T |
| Handout only | no | yes | H |
| Draft | no | no | D |

**Handout only** is handy for backup slides you want ready for questions. If the status bar says "5 slides, 4 in talk", you
have five slides in the file and show four of them.

### Slide numbers

A slide has the same number on the screen and in the handout, so your audience finds slide 50 on paper when you say
"look at slide 50". Only the slides you show are counted. A slide that's only in the handout gets a number in between:
the first one after slide 12 is 12.1, the next one 12.2. A slide you mark as "Talk only" leaves a gap in the handout.

If you'd rather have a handout numbered 1, 2, 3 without gaps, click an empty part of the slide, scroll down the panel
to **Handout slide numbers** and choose **Own numbers**. A slide may then have two numbers. The status bar
shows both: "Slide 7 (handout 9) of 12".

## A short version of your talk

You have an hour's talk, and a workshop gives you twenty minutes. Instead of making a copy, add an edition: a selection of
slides from the same presentation.

1. Click an empty part of a slide, scroll down the panel to **Editions** and click **Add edition**. Call it "Short". Its tag
   is then `short`.
2. Go to a slide the short talk can do without, and type `talk handout` in **Only in**, under **Show in**. Select several
   slides in the strip to change them together.
3. If the short talk needs a slide of its own, such as a summary of what you skipped, type `short` in **Only in** there.

A slide with nothing in **Only in** is in every edition. With tags, it's only in the editions that show one of them. The talk shows
the tag `talk` and the handout shows `handout`: that's what **Show in** writes for you.

Choose **View, Edition…** to see which slides an edition leaves out: they turn pale in the strip. If you present from there, you present
that edition. When you [export](outputs.md#export-an-edition), decker asks which edition you want.

An edition numbers its own slides 1, 2, 3. It can also have a **Values file**, if it prints other
[named values](../write/values.md#make-a-variant). If no edition shows a tag, **View, Problems** tells you, in case it's a typo.

Documents have [editions](../write/editions.md) too.

## The presentation title

What you type as the title on your first slide also becomes the presentation's title, which appears in the footers, the
PDF and PowerPoint. To use a different one, click an empty part of the slide and scroll down the panel to **Title**. The
**Date** is there too. Until you type a title, your footers don't show one.

## Slide size

New slides are 16:9. To change that, click an empty part of the slide, scroll down the panel to **Slide size**, and choose
**Widescreen (16:10)**, **Standard (4:3)**, **A4 landscape** or **A0 poster**.

For any other size, type a **Width** and a **Height** in points, then click **Resize slides**. An inch is 72 points, so slides
that are 10 by 5 inches are 720 by 360.

Everything on your slides and in your layouts gets larger or smaller to fit, text included. Slides with a new shape get a margin on two
sides: if you turn a 16:9 talk into 4:3, it's above and below. One undo brings the old size back.

## Speaker notes

Type what you want to say in the space under the slide. [decker Talk](../talk/presenting.md) shows it to you while you
present. When you're done with a slide, press **Ctrl+Shift+N**: you get a new one, with the cursor in its title.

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
