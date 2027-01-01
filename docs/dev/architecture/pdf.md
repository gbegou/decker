# PDF: the options and the metadata

What a person can choose when a document or a presentation becomes a PDF, what the file says of
itself, and how a file is made that says nothing: for a blind review. The page is the reference of
the dialog and of the engine; the [last section](#where-it-is)
says where it is.

## What a person chooses

One dialog, **Export as PDF**, in Write and in Stage. The file is asked for after it.

| Option | Choices | What it says |
|---|---|---|
| **Pages** (Write) | All, or a list such as `1-3, 7` | Page numbers count from the first page of the file. |
| **Slides** (Stage) | Handout, Talk, All slides, Speaker notes | One sentence each. |
| **PDF standard** | Plain PDF | For reading, printing and sending. Right in most cases. |
| | PDF/A-2b, for archives | For archives and thesis deposits. Needs a date; takes no PDF as a picture. |
| | PDF/UA, accessible | For readers who use a screen reader. Needs a title, a description of every picture, and headings that skip no level. Formulas are [described by decker](#the-words-of-a-formula). |
| | Other… | the seven other levels of PDF/A, for a deposit that asks for one by name |
| **Accessibility tags** | on, off | Let screen readers follow the text, and keep the order of words when copying. Without them the file is smaller. A PDF of some of the pages has none ([Typst cannot tag a part of a document](../typst-problems.md)). |
| **Metadata** | the group below | What PDF viewers show under "Properties". |

Three facts are told in one line under the options, because people ask and there is nothing to
choose: fonts are always embedded; pictures keep their full quality; links and bookmarks are
always there.

No option is shown that does nothing. Typst cannot reduce the pictures, so none is offered for
that. When a standard needs the tags (PDF/UA, and the levels of PDF/A ending in *a*), the box is
checked and cannot be changed.

### The metadata

| Field | When left alone | Else |
|---|---|---|
| **Anonymous file** | off | Write no title, author, subject, keyword or date. |
| **Title** | that of the title block, as plain text | another one, or none |
| **Authors** | the names of the title block | others, or none |
| **Subject** | none | one sentence. The abstract is not taken: viewers show one line. |
| **Keywords** | those of the title block | others, or none |
| **Date** | the time of the export | a date, or none |
| **Language** | the document's; it is only shown | It guides the voice of a screen reader, so it cannot be another than the text's. |

The fields show **what will be written**. A field that follows the title block shows its words in
gray; typing replaces them, emptying the field writes nothing, and a button goes back. In an
anonymous file the fields are empty and cannot be changed: what they held is kept, and comes back
with the box unchecked. `Metadata::written` works
this out once, for the dialog and for the file.

**Hide authors** stands beside *Anonymous file* in Write (the pages of a presentation do not print
its authors by themselves). An anonymous file still has the names that are
printed on its pages; this one leaves the authors, their institutions and their addresses out of
the title block and the running heads. They stay in the document.

### Why in the export dialog, and not in the Document panel

- It is where the question comes up: a person thinks of the metadata, and of the review being
  blind, when sending the file.
- Stage has no Document panel; one dialog serves both apps.
- The panel edits the title block, whose title and authors are printed. Two fields named
  "Title" in one panel would be taken for each other.

What is chosen is kept **in the document**, not in the settings of the app: the next export is
the same, on another computer too, and from the command line. Changing it is an edit that can be
undone. A file that was saved is saved again with it (`OpenFile.quietly`): it said "Not saved" after an export, of work
nobody did. A file with unsaved work stays unsaved. Stage keeps what a page is too (`pdf_slides`), which is only a proposal for the next time. Three choices are for one export only: the list of pages, since a forgotten `1-3` would send
three pages of a thesis, the edition and the values, since the next copy may be for students or another variant, and the tags, which are on unless somebody wants a small file.

In the file, nothing is written for what is left alone:

```toml
hide_authors = true

[file]
anonymous = true
title = "Another title"     # "" for none
authors = ["A. Le Gall"]    # [] for none
subject = "Waves in a tank"
date = "2026-12-24"         # or "none"
```

The standard of a document stays in its layout (`layout.output.pdf_standard`), since the layout
of a university may ask for one. A presentation has no such layout: it has `pdf_standard` among
its settings.

## An anonymous file

### What is taken out

| | |
|---|---|
| Title, authors, subject, keywords | not written, in neither of the two places a PDF has for them (the information dictionary, the XMP packet) |
| Dates of creation and change | not written. **PDF/A demands one**: the file then says 1 January 2000, midnight, the same for everybody and too old to be believed |
| Id of the file | made from the title and the authors in an ordinary file, so that a guessed title could be checked against it. Made from the pages alone here |
| Photographs | EXIF, XMP, IPTC, comments, and the second picture telephones add at the end: overwritten, in pictures, in SVG drawings and in PDF drawings. A picture turned by its EXIF data stays as it was seen |
| PDF drawings | their own title, author and XMP are never carried over |
| File names, paths, the names of the person and of the computer | never written, in any file |

### What stays, and why

- **"Typst 0.14"**, the program that made the file. It names no person. Many blind submissions
  say "pdfTeX". decker writes no name of its own.
- **An XMP packet**, always, because Typst writes one. It has the number of pages, the language,
  the two ids and the name of the program.
- **The language**, for screen readers and the search.
- **The color profile of a photograph**, without which its colors change. Almost always that of a
  standard; that of a screen can have the model of the screen as its name.

### What it cannot do

The dialog says it under the two boxes: *Names printed on the pages stay*, and under **Hide authors**
*Check the rest yourself, such as the acknowledgments*. In full:

- names in the text, the notes, the acknowledgments, the running heads, on slides;
- "our earlier work [3]", and an address such as a repository with a user name in it;
- the credit of a picture that names an author, unless **Hide authors** is on ([which ones](pictures.md#an-anonymous-document));
- the description of a picture, which is in the file for screen readers;
- names inside a drawing;
- the labels of figures and sections, which are kept as the targets of links
  (`fig:kervella-setup`);
- metadata in a JPEG 2000 picture, or in a JPEG compressed twice, inside a PDF made elsewhere.

### What is refused

A half-anonymous file is not written. The sentence says what to do.

| Asked for | Answer |
|---|---|
| Anonymous, and PDF/UA | PDF/UA needs a title in the metadata, and an anonymous file has none. Choose another standard, or keep the metadata. |
| PDF/UA without a title | PDF/UA needs a title. Give the document one, or choose another standard. |
| PDF/A with no date | PDF/A needs a date. Set one, or choose another standard. |
| Some of the pages, with a standard that needs the tags | This standard needs accessibility tags, which only a PDF of all the pages can have. Export all the pages, or choose another standard. |
| No tags, with a standard that needs them | This standard needs accessibility tags. Keep them, or choose another standard. |

## What a standard demands, checked before the export

The dialog lists what is wrong under the standard, as soon as it is chosen, each line leading to
its place in the document. The command line prints the same list. The export can be tried all the
same, for the last word is Typst's: the dialog says that decker may refuse, or the file may not conform. Two sources:

1. **The document**, at once (`decker-session/src/pdf_check.rs`): pictures without a description
   (PDF/UA and the *a* levels), a heading that skips a level (PDF/UA; the titles of slides
   never do), a PDF used as a picture (every level), no title, no
   date, no tags.
2. **Typst**, when the PDF is written: what only the pages tell (a letter no font has, a
   transparent color in PDF/A-1, a picture without a description inside Typst code).

`pdfinfo` prints "Suspects object is wrong type (boolean)" for a tagged PDF. The object is right: `/MarkInfo` says
`/Suspects false`, as PDF/UA-1 asks, and krilla always writes it. Poppler (24.02 here) complains of any `false` there; with
`true` or without the entry it says nothing. qpdf and veraPDF accept the files.

## The words of a formula

A screen reader cannot read a formula from its letters on the page: $a/b$ is an *a* above a *b*.
PDF/UA asks for words with each. decker makes them from the formula itself ("E equals m c squared",
"sum from i equals 1 to n of x sub i"), in every PDF with tags, whatever the standard.

- **From the typeset formula, not from its source** (`decker-typeset/src/spoken`): a notation of the
  document, a function of Typst and a symbol are then said as they are printed. No crate says
  Typst's math, and those for LaTeX or MathML would first need a translation that loses some of it.
- **When the PDF is made**, in the finished pages: the pages of the window need no words, and typing
  would wait for them.
- **In the language of its place**, when it is English, French, German or Spanish. In another one the
  formula is given as signs on one line (`E = m c²`), which most screen readers say in their own
  language. A language is one table in `spoken/words.rs`.
- **Replaced by the person** for a displayed formula, when the meaning is clearer than the signs
  ("the mass is conserved"): **Alt text** in its panel, which shows decker's words in gray until
  others are typed. In the file, `$$ … $$ {#eq:mass alt="the mass is conserved"}`; `alt` on the
  formula of a slide.

The end of a long piece is said ("fraction a plus b, over c, end fraction"), so that two different
formulas do not sound the same. Bold, colors and spaces are not said. Moving through the parts of a
formula would need the MathML of PDF 2.0 (PDF/UA-2), which Typst 0.14 does not write.

## The links from the symbols

With `[layout.symbols] links = true` (as in the Thesis layout), a symbol in a formula leads to its line in the
list of symbols, and that line gives the page where the symbol is first used.

- **The links are put on the finished pages** (`symbol_links.rs`), as the words above are. A `#link` in the source
  would part a symbol from what stands beside it: exponents came out at another height in the trial of a thesis, and
  each formula took longer.
- **A letter says where it comes from.** Typst keeps the place in the source that each letter was made by; for a symbol
  that is its definition, in the module of the notations. A symbol made of two others gives a link for each.
- The line in the list has a label, and the first use of a symbol a mark (`write/symbols.rs`).
- A symbol in a running head or foot is no link: PDF/UA refuses one there. It refuses one in the header of a table that
  is repeated on the next page too: such a file is written without these links.
- The window shows no such links, and an exported Typst project has none. In LaTeX, `\notationlink` makes them with
  `hyperref`, without the pages.

## The same everywhere

| | |
|---|---|
| Command line | `decker typeset paper.dkw --standard a-2b --pages 1-3,7 --anonymous --hide-authors --edition key --values values-B.toml --no-tags`, `--all-editions` for a file of each, and `--title`, `--author` (again for each), `--subject`, `--keyword`, `--date 2026-12-24` |
| Python | `doc.export_pdf(path, standard=None, pages=None, tagged=True, anonymous=None, hide_authors=None, edition=None, values=None, metadata=None)`, the same for a presentation; `check_pdf(…)` for what is missing; `doc.set_metadata(file={…})` to change what is kept |
| Assistants (MCP) | the same names under `pdf` in the `export` tool, which answers with what is missing; `file` and `hide_authors` in the title block tools, to change what is kept |

What is given there is for this export only, and what is not given is as the document says
(`GivenMetadata::over`). Metadata given by hand goes in the file even when the document is anonymous;
asked together, the two are refused. Only
the dialog, `doc.set_metadata` and the title block tool change the document.

## The other formats

Word, PowerPoint, LaTeX, Markdown and Typst projects read the same choices **from the document**: there is
no option for one export, on the command line either. `Metadata::written` says what goes in the
properties of a Word or PowerPoint file (`docProps/core.xml`), and in `hyperref`'s `pdfinfo` for LaTeX. LaTeX gets that
only when the document asks for something of its own. The time of the export is not written there: two exports of one
document are the same file. A date that was given is.

These files have more places for a name than a PDF. In an anonymous one:

| Place | What is done |
|---|---|
| Comments and tracked changes | signed "Author", without a date, as Word does when told to remove personal information |
| The copy of the document kept in a Word file for the way back | the same, without the ORCIDs, the metadata typed for other files, and the comments whose passage is gone; without the authors when they are hidden. The file can still be merged when it comes back |
| Photographs (JPEG, PNG, GIF, WebP) | EXIF, XMP, texts, dates and comments out; a photograph turns as it did |
| SVG drawings | what Inkscape and Illustrator add (names, folders, their own file), `metadata`, comments; the photographs inside are cleaned |
| PDF drawings | put in a new PDF, which has no title and no author |
| MP4 videos | place, dates and telephone out; the film does not move |
| BibTeX files | the paths of the PDFs, the summaries, who added an entry and when, the comments between entries ("Created for …") |
| The PDF somebody makes of the LaTeX folder | empty fields and no date. pdfTeX would copy the title and author of each PDF drawing into it (`PTEX.InfoDict`): it is told not to |

What cannot be cleaned is exported as it is, with a warning that names the file (`export.not-anonymous`). The export also says
that it is anonymous, since that was chosen in the document, perhaps long ago.

It cannot do more than for a PDF ([above](#what-it-cannot-do)), and three things less:

- the names of the files of the document are in a Word file, and are those of the copies in a folder;
- the Typst code of the person (`definitions.typ`, a template of their own) and the class files of `latex/` are copied as they are;
- a class such as `acmart` writes the authors it prints in the PDF it makes: hide them too.

Slides saved as SVG pictures hold the photographs they show: those are cleaned in the same way
(`decker_convert::Cleaner`). Saved as PNG, they hold nothing but the picture.

**The words of a formula** go in a PowerPoint file as the description of its shape. Word has no place for them: Office
math has no description, and only a picture or a table has one. They stay in the copy kept for the way back. LaTeX has none
without the tagging that is still being made for it.

## Where it is

| | |
|---|---|
| `decker-doc/src/properties.rs` | `FileMetadata` (what is asked, kept in the document), `WrittenMetadata` (what is written), `Metadata::written` |
| `decker-typeset/src/output.rs` | `PdfRequest`, `Compiled::pdf_as`: the options, the refusals |
| `decker-typeset/src/pictures_clean.rs` | the metadata of photographs, taken out of the finished file |
| `decker-typeset/src/symbol_links.rs` | the links from the symbols to their list |
| `decker-typeset/src/spoken` | the words of the formulas; `Call::SayFormula` asks for those of one |
| `decker-session/src/pdf_choices.rs` | `PdfChoices`: what is chosen for one file, over what the document says |
| `decker-session/src/pdf_check.rs` | what a standard demands and the document does not give, with places |
| `Call::PdfCheck`, `ExportPdf`, `SlidesExportPdf` | the same in the protocol: the check and the metadata to be written; the file |
| `apps/ui/src/parts/PdfDialog.svelte`, `document/pdf.ts`, `document/pdfSubject.ts` | the dialog, its rules, and what it needs of a document or of a presentation |
| `decker-cli/src/pdf_options.rs` | the options of `decker typeset` |
| `decker-convert/src/anonymous` | the document and the files as an anonymous export of another format takes them |
| `decker-typeset/tests/anonymous.rs`, `decker-convert/tests/anonymous.rs` | search the bytes of the files for every name |
