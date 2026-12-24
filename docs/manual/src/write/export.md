# Exporting

All in the File menu.

![The File menu](../images/write-export.png)

| Export | What you get | For |
|---|---|---|
| **PDF** | the pages as you see them | reading, printing |
| **LaTeX** | a folder with `main.tex`, the bibliography, the pictures, the notations | a journal, a co-author who uses LaTeX |
| **Word file** | a `.docx` with tracked changes and comments as Word's own | co-authors who use Word |
| **pandoc Markdown** | a folder with `main.md`, the bibliography, the pictures | [pandoc](https://pandoc.org), for a web page or an EPUB |
| **Typst project** | a folder that Typst alone can typeset | Typst's web app |

After an export a line under the toolbar says where the file is, and lists what could not be written as it
was.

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

decker does not come with the journals' classes: to typeset the folder yourself, you need a LaTeX
installation that has the class. Formulas are translated from Typst's math. Read the result once before you
send it.
