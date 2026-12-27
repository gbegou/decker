# Exporting

All in the File menu.

![The File menu](../images/write-export.png)

| Export | What you get | For |
|---|---|---|
| **PDF** | the pages as you see them | reading, printing |
| **LaTeX** | a folder with `main.tex`, the bibliography, the pictures, the notations | a journal, a co-author who uses LaTeX |
| **Word file** | a `.docx` with tracked changes and comments as Word's own | co-authors who use Word |
| **pandoc Markdown** | a folder with `main.md`, the bibliography, the pictures | [pandoc](https://pandoc.org), for a web page or an EPUB |
| **Typst project** | a folder that Typst alone can typeset, with the same pages | Typst's web app, a co-author who uses Typst |

After an export a line under the toolbar says where the file is, and lists what could not be written as it
was.

A thesis with its [chapters in files](chapters.md) is exported to LaTeX and Typst with a file for each chapter too, in
`chapters/`. From the window of one chapter, the LaTeX folder typesets that chapter only, until you remove the line
`\includeonly` of `main.tex`. When the Typst pages would not be the same in several files, decker writes one, and says so.

## PDF options

**Export as PDF…** first asks how. Left as it is, it writes a plain PDF of all the pages.

![The options of a PDF](../images/write-pdf.png)

| Option | What it does | When to change it |
|---|---|---|
| **Pages** | Writes some of the pages: `1-3, 7`. Empty means all. | to send one chapter or one page |
| **PDF standard** | *PDF/A-2b* is for keeping: the file needs a date, and no picture may itself be a PDF. *PDF/UA* is for readers who use a screen reader: it needs a title, a description of every picture, and headings that skip no level; formulas are [described for you](formulas.md#formulas-for-a-screen-reader). | an archive, a university or a funder asks for it |
| **Accessibility tags** | Let screen readers follow the text, and keep the order of words when copying. | leave them on, unless the file must be small |
| **Anonymous file** | Writes no title, author, subject, keywords or date, and removes the camera data of the pictures. | a blind review |
| **Hide authors** | Leaves the authors, their institutions and addresses out of the title block and the headers. | a blind review |
| **Title, Authors, Subject, Keywords, Date** | What PDF viewers show under Properties. They follow the title block; empty a field to write nothing. | the file should say something else than its first page |

The fonts are always in the file, the pictures keep their full quality, and links and bookmarks are
always there.

What a standard finds missing is listed as you choose: click a line to go to its place. You can export all
the same, but decker may refuse, or the file may not conform.

![What PDF/UA finds missing](../images/write-pdf-standard.png)

The document keeps these choices, except the pages and the tags. Undo takes them back.

### For a blind review

1. Check **Anonymous file** and **Hide authors**.
2. Read the PDF once: the acknowledgments, "in our earlier work", the names in the text and in the file's own name
   are yours to change.

The credit of a picture that names one of the authors goes with **Hide authors**; the credits of other people stay.

The two choices also hold for Word, LaTeX, Markdown and Typst: the document keeps them. There, **Anonymous file**
also signs the comments and the tracked changes "Author", without a date, and cleans the pictures and the bibliography
that are copied. decker says so after the export, and names a file it could not clean.

A file for a blind review can be PDF/A (its date is then 1 January 2000), but not PDF/UA, which needs a title.

## Typst projects

`main.typ` is made to be read and changed: `See @eq:energy`, `*bold*`, one setting to a line. `decker.typ`, beside
it, holds the layout.

Letters of other scripts (Japanese, Arabic, an emoji) are printed with a font of your computer. `main.typ` names that
font for these letters, and the export says so: the pages are the same where the font is installed.

decker can [import](import.md) the project again. The text, the labels, the figures and the tables come back. The
layout, the comments and who made which change do not: choose the layout again.

## Sending to a journal

1. Choose the journal's [layout](layout.md).
2. **View, Problems**: nothing should be left there.
3. **Export as LaTeX…** and send the folder, zipped.

When the document needs more than pdfLaTeX and BibTeX (an index, a nomenclature, another program), the folder
has a `README.txt` that says how to make the PDF, and a `latexmkrc` that says the same to `latexmk` and
Overleaf.

- **Other scripts.** Japanese, Chinese, Arabic, Cyrillic or emoji stop pdfLaTeX. The folder is then written for
  LuaLaTeX, and the export says which characters asked for it. Many journals take pdfLaTeX only: remove those
  characters if you can.
- **The bibliography.** Entries from Zotero or JabRef are rewritten for BibTeX (`journaltitle` becomes `journal`,
  `date` becomes `year`). Your own file does not change.
- **SVG pictures** are converted to PDF. In a Word file or a PowerPoint deck, an SVG goes with a PNG of it, for
  programs that do not draw SVG.
- **Comments and tracked changes** stay in your document: a journal or arXiv shows the source to others. The export says
  so, and writes the changes as if you had accepted them all.
- **Long tables** go on the next page in one column (`longtable`). LaTeX cannot do that in two columns: the export says
  so, and you may have to make two tables.

decker does not come with the journals' classes: to typeset the folder yourself, you need a LaTeX
installation that has the class. Formulas are translated from Typst's math. Read the result once before you
send it.
