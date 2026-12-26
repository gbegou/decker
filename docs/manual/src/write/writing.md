# Writing

You type on the pages as they will be printed.

![The window of decker Write](../images/write-window.png)

- On the left, the **outline**: a click goes to that heading. The section you are in is marked, and the arrow keys go from one to
  the next.
- At the bottom, the status bar: the page you read and how many there are, words (of the text, of what is selected, of this section),
  whether the file is saved, the language, the spelling, the zoom. When the window is narrow, the
  page is drawn smaller so that its whole width shows, until you choose a zoom.
- On the right, a **panel** opens when something can be changed: a formula, a figure, a heading.
  **F4** puts the keyboard in it, and **View, Properties** shows or hides it.

A document opens at its start, with a button to **continue at** the section you left it in. That place is kept on your
computer, never in the document.

## Kinds of paragraph

The list at the left of the toolbar says what the paragraph is: ordinary text, a heading of three
levels, a bulleted or numbered list, a quotation, a theorem, a definition, a proof… The usual ones are in the
**Format** menu too, with keys: **Ctrl+Alt+1**, **2**, **3** for headings, **Ctrl+Alt+0** for ordinary text,
**Ctrl+Shift+L** for bullets, **Ctrl+Shift+O** for a numbered list.

- **Enter** starts a new paragraph. In a list it starts a new item; on an empty item it goes out one
  level, then leaves the list.
- **Tab** makes an item of a list one level deeper, **Shift+Tab** brings it back.
- **Ctrl+Enter** starts a new page.

Headings, theorems, figures and equations are numbered by decker. Never type a number yourself: refer
to things [by their label](references.md), and the numbers stay right.

**Insert, Appendix** adds the title of an appendix: that section and those after it are lettered A, B…

For a heading without a number, put the cursor in it and look at the panel: **Numbered**.

## Styles

**Ctrl+B** bold, **Ctrl+I** italic, **Ctrl+U** underlined; the Format menu has the others:
superscript, small caps, highlight, color. **Ctrl+\\** clears them.

**Ctrl+K** makes a link of the selected words. **Format, Open link** follows it.

Text typed with Markdown signs stays as typed: `**bold**` is not made bold. To bring in text written
in Markdown, copy it and choose **Edit, Paste as Markdown**.

## Footnotes, contents, index

- **Insert, Footnote** (Ctrl+Alt+F) puts a footnote at the cursor; you then type in the footnote. **Enter** or
  **Escape** takes you back to the sentence. The layout can print the notes together at the end instead
  (**Endnotes**): they then come just before the bibliography, as in books.
- **Insert, Table of contents**, **List of figures**, **List of tables** follow the document as it
  changes.
- **Insert, Index entry** (Ctrl+Alt+X) marks a word for the index, and **Insert, Index** prints it.
  A mark prints nothing where it is; [**View, Show labels**](references.md#labels) shows them in the margin.

## Copy and paste

Copying from decker keeps everything. What you paste from Word or from a web page comes with its
headings, lists and tables; cells copied from a spreadsheet become a table, a picture becomes a figure.
[BibTeX](bibliography.md) and [LaTeX formulas](formulas.md) are read too. **Ctrl+Shift+V** pastes the words alone.

A picture dropped on a page becomes a figure after the paragraph you drop it on.

## Finding

**Ctrl+F** finds and replaces: type the words, which are all marked on the pages; **Enter** goes to the next one, **Tab** goes to what replaces
them, where **Enter** replaces one and shows the next. **Escape** closes the bar.
When the title, the abstract or the keywords have the words too, the bar says so: **Replace in title block**
changes them there.

![Finding a word](../images/write-find.png)

**Ctrl+Shift+P** finds a command: type a few letters of its name, or another word for it: "margin" finds **Document
and layout**, "print" finds **Export as PDF…**.

![Finding a command](../images/write-palette.png)

## Without the mouse

- **F10** goes to the menus; the arrows move in them.
- A click on **×** closes a panel. Open several: each takes the height it needs, and the long ones share the rest.
- **F6** goes to the next panel, **Shift+F6** to the one before. A panel you open with a command has the
  keyboard at once.
- **Escape** in a panel takes you back to the text, where you were.
- **Shift+F10** or the menu key opens the menu of the word at the cursor.

The same keys work in [decker Stage](../stage/slides.md).
