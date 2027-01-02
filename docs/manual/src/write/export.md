# Exporting

You'll find every export in the File menu.

![The File menu](../images/write-export.png)

| Export | What you get | Good for |
|---|---|---|
| **PDF** | your pages, typeset as in decker Write | reading, printing |
| **LaTeX** | a folder with `main.tex`, the bibliography, the pictures and the notations | journals, co-authors who use LaTeX |
| **Word file** | a `.docx`, with tracked changes and comments as Word's own | co-authors who use Word |
| **pandoc Markdown** | a folder with `main.md`, the bibliography and the pictures | making a web page or an EPUB with [pandoc](https://pandoc.org) |
| **Typst project** | a folder that Typst can typeset without decker, with the same pages | Typst's web app, co-authors who use Typst |

After each export, a line under the toolbar tells you where the file is and lists anything decker couldn't carry over
exactly. Click **Open** to see the result, or **Show in folder** to attach it to an email.

The exports read like your PDF: the same numbers, "Equation (2)" and not "Equation 2", the same citations. Word and
PowerPoint also get the same list of references. In LaTeX, the journal's own style prints that list, so its entries may
look a little different; decker tells you after the export. If your citation style uses footnotes, Word shows the authors and
the year in brackets instead.

Word and LaTeX get the same quotation marks as your PDF: you type `"tank"`, and they have “tank” in English, „tank“ in German and
« tank » in French, also for a passage in another language. Code keeps what you typed.

In a Word file, a table's columns are as wide as what's in them, as in your PDF. If you
[set a width](figures.md#a-table) yourself, Word keeps it.

If your thesis has its [chapters in files](chapters.md), the LaTeX and Typst exports have a `chapters/` folder with one
file per chapter too. When splitting a Typst export would change the pages, decker writes
a single file and tells you.

When a chapter is [open alone](chapters.md#open-one-chapter-alone), decker asks whether you want **Chapter only** or the
**Whole document**. A chapter exported alone keeps its numbers, and references to other chapters become plain text, such as "Figure 2.1".
In LaTeX you get every chapter either way, and `main.tex` has an `\includeonly` line that prints yours; delete it to
print them all. For pandoc Markdown, open the whole document.

## PDF options

**Export as PDF…** (Ctrl+Shift+E, or Ctrl+P) opens a box with these options. If you leave it as it is, you get an ordinary PDF
with every page.

![PDF options](../images/write-pdf.png)

| Option | What it does | When to change it |
|---|---|---|
| **Pages** | Exports only some pages: `1-3, 7`. Leave it empty for all of them. | You want to send one chapter or one page. |
| **PDF standard** | *PDF/A-2b* is for archiving. It needs a date, and none of your pictures can be PDFs. *PDF/UA* is for people who use a screen reader. It needs a title, alt text for every picture, and headings that don't skip a level; decker [describes the formulas for you](formulas.md#formulas-for-a-screen-reader). | An archive, a university or a funder asks for it. |
| **Values** | Prints the [named values](values.md) from another file. You only see this list if the document has several. | You're making a variant of an exam. |
| **Edition** | Prints one [edition](../editions.md), without the blocks that are for others. You only see this list if the document has tagged blocks, editions, [solutions](exams.md) or answer spaces. | You want your team's copy, an exam with its solutions, or its answer booklet. **All editions** writes [one file for each](../editions.md#export-an-edition). |
| **Accessibility tags** | Let screen readers follow the text, and keep words in order when someone copies from the PDF. | Leave them on, unless you need a very small file. |
| **Anonymous file** | Leaves the title, author, subject, keywords and date out of the file's properties, and removes the camera data from pictures. | The paper goes to a blind review. |
| **Hide authors** | Leaves the authors, their institutions and their addresses out of the title block and the headers. | The paper goes to a blind review. |
| **Title, Authors, Subject, Keywords, Date** | What PDF viewers show under Properties. decker fills them in from the title block; clear a field to leave it out. | You want the file to say something different from its first page. |

Fonts are always included, pictures keep their full quality, and links and bookmarks are always there.

If you choose a standard, decker lists what's missing. Click a line to go and fix it. You can export
anyway, but decker may refuse, or the file may not meet the standard.

![What PDF/UA finds missing](../images/write-pdf-standard.png)

You don't need to set most of these again next time. decker keeps them in the document, so they also work on another computer.
Only the pages, the tags, the edition and the values go back to normal. If your document was already saved, decker saves it
again to include them. You can undo them.

### For a blind review

1. Check **Anonymous file** and **Hide authors**.
2. Read the PDF once. decker can't spot your name in the text, the acknowledgments, phrases like "in our earlier
   work", or the file name, so change those yourself.

With **Hide authors** on, picture credits that name one of the authors disappear too. Other people's credits stay.

Because the document keeps both choices, they also apply when you export to Word, LaTeX, Markdown or Typst. There,
**Anonymous file** signs comments and tracked changes "Author", without a date, and cleans the pictures and
bibliography that go with the export. decker confirms this after the export and names any file it couldn't clean.

An anonymous file can be PDF/A (its date is then 1 January 2000), but not PDF/UA, because that needs a title.

## Typst projects

`main.typ` is easy to read and edit: `See @eq:energy`, `*bold*`, one setting per line. `decker.typ`, next to
it, holds the layout.

If you wrote some Arabic, its font is in the project's `fonts` folder. decker prints Japanese, emoji and other scripts it has
no font for with a font from your computer.
`main.typ` names that font, and the export tells you so. Install it on any other computer where you want the same
pages.

If the project has a `fonts` folder, tell Typst about it: `typst compile --font-path fonts main.typ`. Otherwise it
may use another font, for example in your SVG pictures.

You can [import](import.md) the project back into decker. The text, labels, figures and tables come back. The layout and
the comments don't, nor does the record of who changed what, so you'll have to choose the layout again.

## Sending to a journal

1. Choose the journal's [layout](layout.md).
2. Open **View, Problems** and fix anything still listed.
3. Choose **Export as LaTeX…**, zip the folder and send it.

If your document needs more than pdfLaTeX and BibTeX, for example because it has an index or a list of symbols, the
folder also contains a `README.txt` that explains how to make the PDF. A `latexmkrc` file gives `latexmk` and Overleaf
the same instructions.

- **The layout.** A journal's class sets the page itself. For any other layout, decker writes the paper size, margins,
  numbering, headers and footers, but not the fonts. If you use a watermark or endnotes, it tells you they're left out.
- **Other scripts.** pdfLaTeX stops at Japanese, Chinese, Arabic, Cyrillic or emoji. If you have any, decker writes the
  folder for LuaLaTeX instead, adds its font for Arabic if you need it, and tells you which characters are the reason. Many
  journals only accept pdfLaTeX, so take those characters out if you can.
- **The bibliography.** decker rewrites Zotero and JabRef entries for BibTeX (`journaltitle` becomes `journal`,
  `date` becomes `year`). Your own file doesn't change.
- **Contents in Word**: Word fills in the page numbers when it opens the file; say **Yes** when it asks to update the
  fields. In LibreOffice, right-click the contents and choose **Update Index**.
- **SVG pictures** become PDFs. In Word and PowerPoint exports, each SVG comes with a PNG copy for programs that can't
  show SVG.
- **Comments and tracked changes** aren't exported, because journals and arXiv may show your source to others. The text
  is exported as if you'd accepted every change, and decker tells you so.
- **Long tables** continue on the next page in a one-column layout (`longtable`). LaTeX can't do that in two columns:
  decker warns you, and you may have to split the table.

If you want to typeset the folder yourself, you need a LaTeX installation with the journal's class, because decker
doesn't come with it. decker translates your formulas from Typst's math syntax, so read through the result
before you send it.
