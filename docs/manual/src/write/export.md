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

decker does not come with the journals' classes: to typeset the folder yourself, you need a LaTeX
installation that has the class. Formulas are translated from Typst's math. Read the result once before you
send it.
