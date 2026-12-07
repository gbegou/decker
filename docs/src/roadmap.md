# Roadmap

What is not there yet, roughly in order of usefulness:

1. Python: `decker-slides` on PyPI: the workflow is ready; the project owner's one-time
   PyPI setup (see [Contributing](development.md#releases)) and a first tag remain.
2. Word documents: surface charts (3-D surfaces and contour maps).

## Written documents

The next large piece: a word processor beside the slide editor, in the same application, for
papers and reports that must also leave as **LaTeX with a journal class**. Agreed so far:

- **The document is structure**: headings, paragraphs, lists, equations, figures, tables,
  citations, cross-references. Typst typesets it into pages for the screen and the PDF; a
  LaTeX writer reads the same structure. Typing uses the text engine of the slides.
- **Saved as readable Markdown**: a folder with `paper.md` (a title block, the text, `@key`
  citations, labels as `{#eq:name}`), `assets/`, `notations.toml` and the bibliography. It
  is decker's save format in Markdown's clothes, not rule-abiding Markdown: maths is in
  **Typst** syntax, which other Markdown tools will not render.
- **Figures and drawings are separate files**, referenced from the text like images: a
  picture, a decker drawing (`.fig.json`: shapes, arrows, text, formulas, as on a slide,
  drawn with the slide editor and reusable in decks), or a Typst/CeTZ source. They sit in
  the flow of the text with a caption and a label; shapes placed freely on a page are not
  planned at first. Simple tables are Markdown tables, others a decker table in a file.
- **Notations, acronyms and the bibliography** work as in decks, with the same managers.
- **LaTeX export**: `main.tex` for a journal class (`article`, `jfm`, `elsarticle`,
  `revtex4-2`, `IEEEtran`, `llncs`, `svjour3`, `amsart`, `acmart`), the notations as commands, the `.bib`,
  figures as files; maths converted from Typst.
- **Layouts go both ways**: a layout (page, margins, columns, fonts, headings) is exported
  to and imported from a Typst template and a LaTeX class or preamble, for technical
  reports as well as journals. A layout may also name a LaTeX class used as it is.
- **Preview with LaTeX**: beside the Typst page view used for typing, the document can be
  compiled with LaTeX (when one is installed) to see exactly what the journal will print.

Done so far (see [Written documents](papers.md)): the Markdown file, typesetting with caret
positions (a 30-page document is retypeset in about 70 ms after a keystroke), the editor (a
page view to type in, block styles, equations, figures (with panels, as subfigures, alternative text, landscape pages, and across the columns of a two-column page), tables with aligned columns, column widths and merged cells, footnotes, the title
block, theorems and proofs, quotations, paragraph and character styles of one's own (defined in Typst), chapters (for theses and books), a front matter numbered i, ii, iii, code listings, endnotes, numbered lists that start at any number, two-sided layouts for binding, watermarks, title pages, tables ruled round every cell, headings numbered I.A.1 or A.1 in every format, equation numbers on the left, numbered lists labelled 1. a. i. or (1) (a) (i), footnotes numbered *, †, ‡ or a, b, c, hyphenation on or off, the bibliography and notation managers, find and replace, spell checking, tables of contents, comments, links, line numbers, a word count, page breaks, landscape pages for wide tables and figures, tables that go on over several pages, underline, strikethrough, superscripts, subscripts, small capitals and highlighting, copy and paste with formatting (to and from Word and browsers), completion of `@` names, layouts, undo, the outline), the PDF (PDF/A for archives, PDF/UA accessible to screen readers), the LaTeX export with converted formulas, the Typst project
export, the Word export with editable equations, the export for pandoc (with the page, size and class options as its LaTeX template's variables, read back on import), layouts to and from LaTeX, Typst and Word templates (with the names and numbering of figures and tables a journal asks for, and numbering within sections as theses and reports have it). Pandoc Markdown is imported too (metadata, crossref labels, citations, raw Typst). So is a Typst document: its markup as structure, its rules as the layout, the rest kept as Typst; the Typst project decker exports comes back as the same document. A journal's CSL citation style can be added from its file. Citations take a locator (`@key[p. 12]`) and references another word or none (`@fig:a[]`), or the page of the block (`@fig:a[page]`). Sections are moved and their levels changed from the outline. Terms are marked for an index, which LaTeX (makeidx) and Word (`XE` and `INDEX` fields) get and give back. Edits can be tracked changes, reviewed and accepted or rejected, kept to and from Word, LaTeX (the changes package) and pandoc. Real papers of arXiv import and typeset: bibliographies Typst cannot read are mended when typesetting, brackets after a superscript stay text, and the formulas of older sources (unbraced arguments, text fonts, `\choose`, `\stackrel`, sized delimiters, half-open intervals) are converted; IEEE and EPL author blocks and the page of a template's own `.sty` are read; the physics and braket packages' commands are converted, and a formula not converted says why. Over the first 30 arXiv papers of 2021, the formulas not converted went from about 520 to 100, most of them TikZ pictures and tables; all 30 typeset, most within a page or two of the original, a journal's own `.cls` giving its page and columns. A command whose definition Typst cannot read stays its LaTeX source rather than stop the typesetting. The page of A&A, MNRAS, ACM and JHEP papers is read as their classes set it (two columns, the class's own lengths after `geometry`, plain TeX assignments): eight March 2021 papers that came out at about twice their length now come within a few pages of it, the A&A one at the same count. Pictures are cropped (`trim` and `clip` in LaTeX, Word's crop), from the figure's panel too.

Drawings are made and edited from the document, with the tools of the slides.

Captions and the cells of tables are typed on the page. The preview with LaTeX shows the
document as the LaTeX of the computer typesets it.

A LaTeX document is imported: text, formulas, figures, tables, the title block, the
bibliography, its commands as notations; what is not described is kept as LaTeX. So is a
Word document: equations converted to Typst, pictures, tables, cross-references, the
citations of Zotero, Mendeley, EndNote and Word, theorems and proofs.

Stages, each merged when it works:

1. A prototype answering the main risk: a 30-page document retypeset fast enough to type
   in, with the caret placed across paragraphs and pages. *Done.*
2. The core editor: page view, headings, lists, styles, undo, outline, the Markdown file,
   PDF export. *Done.*
3. Scientific content: numbered equations, figures and tables with captions,
   cross-references, citations, notations. *Done; decker drawings are figures, made and edited with the tools of the slides.*
4. LaTeX export, checked by compiling it. *Done.*
5. The preview with LaTeX; layouts imported and exported (Typst templates, LaTeX classes).
   *Done, and a Typst template of one's own typesets the document as it is.*
6. Two columns, footnotes, appendices, more journal classes. *Done, with the classes of
   Elsevier, APS, IEEE, Springer (LNCS and journals), the AMS and the ACM.*
7. Word export, then imports. *Done: the Word export with the lists of notations and
   acronyms, the imports of LaTeX and Word documents.*

Not planned at first: collaborative editing, free page layout. (Tracked changes, first left
out, are there.)
