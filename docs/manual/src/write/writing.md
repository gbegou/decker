# Writing

You type straight onto the pages, and they look the way they'll print.

![The decker Write window](../images/write-window.png)

- On the left is the **outline**. Click a heading to go there. The section you're in is marked, and the arrow keys
  move from one heading to the next.
- At the bottom, the status bar shows the page you're on, the word count (whole text, this section and whatever you've
  selected), whether the file is saved, the language, the spelling and the zoom. In a narrow window, decker
  shrinks the page to fit until you choose a zoom yourself.
- If decker finds something wrong, such as a missing picture, the status bar shows a button like **3 problems**. Click it
  to open the **Problems** list. The list opens by itself for the first error, but once you close it, it stays closed.
- On the right, a **panel** opens when there's something to set: for a formula, a figure or a heading, say.
  **F4** moves the keyboard into it, and **View, Properties** shows or hides it.

A document opens at the first page, with a **Continue at** button that takes you back to the section where you
stopped. decker remembers that place on your computer, not in the document, so your co-authors won't see it.

Double-click a word to select it. A number counts as one word, with its unit sign: `0.8`, `1e-3`, `12 %`. Triple-click
to select the paragraph.

## Paragraph styles

Use the list in the toolbar to turn a paragraph into a heading (three levels), a bulleted or
numbered list, a quotation, a theorem, a definition, a proof and so on. You'll find the usual ones in the **Format**
menu too, with these shortcuts:

| | |
|---|---|
| Headings | **Ctrl+Alt+1**, **2**, **3** |
| Ordinary text | **Ctrl+Alt+0** |
| Bullets | **Ctrl+Shift+L** |
| Numbered list | **Ctrl+Shift+O** |

As you type:

- **Enter** starts a new paragraph, or a new item in a list. On an empty item it moves out one level, then
  out of the list.
- **Tab** moves a list item one level in, and **Shift+Tab** one level out.
- **Ctrl+Enter** starts a new page.
- In a table, **Enter** goes to the cell below. In the last row, it takes you out, to a new paragraph under the table. That's
  how you go on writing when a table ends your document.

decker numbers headings, theorems, figures and equations for you. Don't type numbers yourself: refer to things
[by their label](references.md), and the numbers stay right.

If you don't want a number on a heading, put the cursor in it and turn off **Numbered** in the panel.

To start an appendix, choose **Insert, Appendix**. That section and the ones after it are lettered A, B…

## Bold, italic and links

**Ctrl+B** is bold, **Ctrl+I** italic, **Ctrl+U** underlined. Select some words first, or press the keys and type: what
you type is bold until you press **Ctrl+B** again or move the cursor. The Format menu has the rest: superscript, small
caps, highlight, color. **Ctrl+\\** clears them all.

To make a link, select some words and press **Ctrl+K**. **Format, Open link** follows it.

If you're used to Markdown, note that decker leaves `**bold**` as you typed it. To bring in text written in Markdown,
copy it and choose **Edit, Paste as Markdown**.

## Footnotes, contents, index

- **Insert, Footnote** (Ctrl+Alt+F) adds a footnote at the cursor and moves you into it. When you've typed it,
  **Enter** or **Escape** takes you back to your sentence. If you'd rather have the notes together at the end, just
  before the bibliography, turn on **Endnotes** in the layout.
- **Insert, Table of contents** adds a table that keeps itself up to date. In the same menu, **List of tables**
  does this for tables, and **List of figures** for figures.
- **Insert, Index entry** (Ctrl+Alt+X) marks a word for the index, and **Insert, Index** prints the index. The
  mark itself never prints; to see your marks in the margin, choose [**View, Show labels**](references.md#labels).

## Copy and paste

Copying within decker keeps everything. Text from Word or a web page keeps its
headings, lists and tables. Cells from a spreadsheet become a table, and a picture becomes a figure. You can also
paste [BibTeX](bibliography.md) and [LaTeX formulas](formulas.md). To paste plain text only, press **Ctrl+Shift+V**.

If you drop a picture on a page, it becomes a figure after that paragraph.

## Finding

Press **Ctrl+F** and type what you're looking for. decker marks every match on the pages, and **Enter** goes to the
next one. To replace them, press **Tab** and type the new text; there, **Enter** replaces one match and moves to the
next. **Escape** closes the bar.

If the title, the abstract or the keywords match too, the bar tells you, and **Replace in title block**
changes them there.

![Finding a word](../images/write-find.png)

To find a command, press **Ctrl+Shift+P** and type a few letters of its name, or another word for it. For example,
"margin" finds **Document and layout** and "print" finds **Export as PDF…**.

![Finding a command](../images/write-palette.png)

## Without the mouse

- **F10** goes to the menus, and the arrow keys move around in them.
- **F6** goes to the next panel and **Shift+F6** to the previous one. When you open a panel with a command, you're in
  it already.
- **Escape** takes you from a panel back to where you were in the text.
- **Shift+F10** or the menu key opens the right-click menu for the word at the cursor.

The same keys work in [decker Stage](../stage/slides.md).

You can keep several panels open at once; they share the height. Click **×** to close one.
