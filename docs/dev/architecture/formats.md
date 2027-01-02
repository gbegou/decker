# Other formats

Importing and exporting: LaTeX, Word, PowerPoint, pandoc, Typst.

## How a conversion is made

Everything about other formats is in `decker-convert`, one module a direction:

| Format | Out | In |
|---|---|---|
| Typst | `typst_project` (a folder Typst alone can typeset) | `from_typst` (Typst written by hand, or by `typst_project`) |
| LaTeX | `latex` | `from_latex`, on the reader `decker-tex` |
| Word | `docx` | `from_docx` |
| pandoc Markdown | `pandoc` | `from_pandoc` |
| PowerPoint (presentations) | `pptx` | `from_pptx` (PowerPoint's, LibreOffice's and decker's files) |
| HTML (the clipboard) | `html::write` (a fragment) | `html::read` (a page or fragment: Word, browsers, Google Docs) |

A document that is to name nobody is made ready for every way out by the module `anonymous`
([pdf.md](pdf.md#the-other-formats)).

The clipboard is not a file format but uses the same crate: `html` writes the selection as
an HTML fragment and reads the HTML of other programs as blocks, so that both are tested
without a browser. The session knows nothing of HTML (it does not use `decker-convert`):
the host (`decker-host/src/clipboard.rs`) turns the selection the session gives
(`OpenDocument::copied_parts`) into HTML, and HTML into blocks that go to the session as
`Input::PasteBlocks`, or to a presentation as `Command::PasteBlocks`. There
(`decker-slides/src/edit/pasted.rs`) each block is a paragraph that looks as the one it is pasted in, and plain text
(`Command::PastePlain`) is a paragraph a line: the signs Word and the browsers put before the points of a list in plain
text become its bullets and levels. The window only carries strings and bytes (`pastedRich` and `copyRich` of the
backend; the app reads the HTML itself, in `decker/src/pasted.rs`, since a web view gives it to a page only while it
answers the key). The decision what a paste does is `ui/src/document/clipboard.ts`, for both (`slides/paste.ts` does it on a slide): it also knows BibTeX, one formula
of LaTeX, which `ReadLatexFormula` turns into Typst math, and columns separated by tabs.

PowerPoint is the one format for presentations: `pptx` writes a `decker_slides`
presentation and `from_pptx` reads one, sharing with Word the zip, the XML, the
relationships, the sizes of pictures and the formulas (`docx/omml`). Placeholders are
written on the masters and layouts, so a file edited in PowerPoint keeps its themes;
builds and transitions are PowerPoint's own. On the way in, what a theme or a layout
already says is not repeated on the slide.

A color of the theme (`accent`, see [Colors by role](themes.md#colors-by-role)) is a color of the theme in PowerPoint too, both ways:

| In decker | In the theme part | On a slide |
|---|---|---|
| `text`, `background` | `dk1`, `lt1` | `tx1`, `bg1` |
| `quiet` | `dk2` | `tx2` |
| `accent` | `accent1` | `accent1` |
| `color1` to `color5` | `accent2` to `accent6` | `accent2` to `accent6` |

- The file has one slide master, made from the first theme. A layout or a slide with other colors (of another theme, or a
  layout that changes them) is written with the colors themselves, as its roles would name those of the master.
- A theme without colors is written with decker's own, under the name `decker`; read back, that name is no choice, and
  neither is `Office`.
- "Lighter 40%" and "Darker 25%" of PowerPoint (`lumMod`, `lumOff`) are `accent+40` and `accent-25`, both ways. Another change of
  a color of the theme (`tint`, `shade`) makes it a fixed color, since decker has no such change, except in the style of a
  table (below). The names follow the mapping of the master
  (`p:clrMap`), so the text of a dark design is its text.
- The cells of a table made in PowerPoint say no color: they come from the table's style, which `ppt/tableStyles.xml`
  describes (`from_pptx/table_styles.rs`). Each cell gets the color, the bold and the line its place gives it (header, one row in
  two, last column…), as a shade of the theme (`accent+75` for the pale rows): the nearest decker has, so that the table
  follows the theme. The style of every new table is known without its description, which python-pptx does not write. decker
  has one line for a whole table: the one inside it. On the way out the cells say their colors and no style is named.
- A ready-made shape (`a:prstGeom`) becomes a path by the formulas of the standard: `presets.rs` for straight ones, `drawings.rs`
  for those with curves or several paths. A free one (`a:custGeom`) is drawn by the same pen (`pen.rs`). Paths that are not filled
  and outlined alike (the lid of a can, the eyes of a face) are the elements of a group.
- The words of a shape go in the part of it Office puts them in (`area`): the text rectangle of the standard's formulas, which
  `text_areas.txt` lists for the shapes drawn and `guides.rs` computes, or the `a:rect` of a free one, less the room the text has
  around it when it is not the usual one. Written back, it is the `a:rect` of a path, and room around the text of a
  rectangle or an ellipse. A shape drawn in Stage has its area from the start (`Polygon::area`, `ellipse_area`). An ellipse of a
  file made before, without one, has its words across all of it, and PowerPoint puts them in the middle of its own: they
  come back with that area.
- A picture in another outline than a rectangle, a round one or an ellipse has the path of it as its mask (`mask = "path"`). A shape
  filled with a picture is that picture; with a line or words, a group of it and of the shape over it.
- A picture repeated to fill a shape or a slide (`a:tile`) is one SVG of the size of it, made at the import, which holds the file and
  says where its copies go (`tiled.rs`): decker has no repeated picture, and a shape that is made larger stretches it.
- The heads of a line (`a:headEnd`, `a:tailEnd`) are `heads` on an open path: an arc, a free path, a connector with corners or a
  curve, which becomes a path and no longer holds to the shapes it joined. Every head is a triangle.
- In a SmartArt diagram, words that have a place of their own (`dsp:txXfrm`) are a text box over the shape.
- The direction of a paragraph (`rtl`) is that of the file: its own, its list style's, its placeholder's, its master's. Only when
  none says it does the first letter.
- The number format of a chart (`c:numFmt`) is that of its axis and of the values written on it: digits, commas, currency, units
  (`format` of `charts/read.rs`, `written` in the source). A point with a label of its own (`c:dLbl`) has a line of its own in the source.
- A table whose columns go from the right (`rtl` of `a:tblPr`) is `rtl = true`, both ways.
- The words of a shape take the color of the shape's style (`a:fontRef`): white, most often.
- The picture behind a slide, a layout or a master (`a:blipFill` of `p:bg`) is an element at the back, since decker's
  backgrounds are colors. A slide with a background of its own, or that hides the shapes of its master (`showMasterSp`), must
  not show them: it uses a variant of its layout, named after it ("Title Slide 2"), without that picture or those shapes
  (`from_pptx/backgrounds.rs`). Slides with the same needs share one.
- A gradient (`a:gradFill`) keeps its colors, their places and its angle or its center, both ways, in a shape, behind a slide and
  on the master. Of more than six colors, those that tell the most stay; a gradient in rectangles (`a:path path="rect"`) becomes one
  in circles. Both are said.
- A shape or a background that names a style of the theme (`a:fillRef`, `a:lnRef`, `p:bgRef`) has the fill the theme part gives
  it, with its own color in the place of `phClr`, and the width of its line.
- A layout can swap the light and dark colors of its master (`a:overrideClrMapping`): it is read under these names, with the color
  of its text said on it and on its placeholders. A slide that swaps them itself has its texts in the colors they have there.
- The numbers of a list are `a:buAutoNum` both ways, with `startAt` where the count does not go on; the patterns are those of
  Typst (`1.`, `a)`, `(i)`; table `NUMBERINGS` of `pptx/lists.rs`). The sign, the size and the color of each level of a list are
  in the text styles of the master (`p:bodyStyle`, levels 1 to 5) and in those of a layout's placeholders.
- A color seen through (`a:alpha`) and a picture seen through (`a:alphaModFix`) stay so, both ways. A fill of which nothing is seen
  is none.
- An object of another program (`p:oleObj`) is read as the picture PowerPoint keeps of it.
- The number of the slide is `{{slide}}` on a layout, and on a slide in the layout's place for it; elsewhere on a slide, where
  decker does not count, it is the number the file shows.
- In Wingdings and Symbol the letters show signs: they become the signs (`symbol_fonts.rs`, for Word too).
- decker turns a text white or black by itself where it would not be read on its slide. PowerPoint does not, so the file says
  that color (`pptx/looks.rs`); read back, it is dropped where decker would give it anyway.
- The white plate of a picture on a [dark slide](themes.md#dark-slides-and-figures) is a white fill of the picture. An SVG on a
  plate goes in as its PNG alone, since LibreOffice does not draw the fill behind an SVG. On the way in, a
  picture without that fill on a dark slide has `plate = false`.
- What a theme draws on every slide is on the master, in the colors of the master. On a slide whose own background turns these
  texts another color ([Dark slides and text](themes.md#dark-slides-and-text)) it would not be read, so that slide hides the master's shapes (`showMasterSp`) and has them as
  shapes of its own, in its colors (`pptx/variables.rs`). Read back, these copies are dropped, since decker draws those of the theme.

Formulas have their own modules under `math`: `latex` and `omml` write a formula (Typst
math) as LaTeX and as Word's math, `from_latex` and `from_omml` read them. Typst's own
parser reads the formula, and Typst's own table of symbols (`math/symbols.rs`) names
them, so that nothing about Typst math is written twice.

### The macros of a LaTeX paper

A macro whose body is the symbol of a formula becomes a notation (`from_latex/notations.rs`): the source is read a
second time with those names kept (`decker_tex::Kept`), and they stay names in the formulas. What only LaTeX can work
out is expanded as before: a delimiter without its pair, a script alone, an optional argument, a name that Typst or
LaTeX has already. `from_latex/styles.rs` reads the macros of the `.sty` files beside the source, for the commands that
nothing else knows.

### The Typst that is exported

decker typesets its own pages from a Typst source full of marks: they tell which letter was clicked. The Typst
project is for people, so it is written a second time from the same tree (`decker-typeset/src/source`):

| Step | Where | What it does |
|---|---|---|
| The tree | `write`, `slides` | the same for both, so nothing is said twice |
| Taking out | `source/plain.rs` | the marks and the settings the template has by itself |
| Writing | `source/readable.rs` | `*bold*`, `@fig:tank`, `= Title <sec:x>`, one argument to a line |
| Checking | `alike.rs`, `exported.rs` | the two are typeset, and every letter, line and picture must be at the same place |

**Lengths** are written as they were given (`210mm`) when Typst reads both as the same length; both sources do it, so
they stay one. **Other scripts** are printed with a font Typst alone would not choose: `borrowed.rs` writes a rule for
those letters, `#show regex("…"): set text(font: "Noto Serif Thai")`. A rule, and not one font more with `covers` in the
lists of fonts: titles, code and each box of a slide have a list of their own. When the pages with these rules are not
the same, the source is written without them.

When the pages differ, the exact source is exported instead, and the log says so: an ugly file is better than a wrong
one. `tests/readable.rs` fails when this happens for a sample. `tests/outside/run.sh typst` compares the pages drawn
by Typst's own command with decker's.

What decker exports, `from_typst/exported.rs` reads back: a function added to the template needs a line there, and
`from_typst/tests.rs` exports a whole document and imports it again.

**Words before a citation** (`[see @smith2022]`). Typst's `cite` has a place for the page (`supplement`) and none for
them, so decker writes them as text, where the citation style has them; Word and PowerPoint print the same.

| The style has its brackets | Printed | In the Typst exported | Read back |
|---|---|---|---|
| around the whole citation (APA, Chicago, Vancouver, Elsevier, APS…) | `(see Smith, 2022)` | `(see #box[#decker.bare(cite(…)))]` | in the citation: its bracket is open before the box |
| around each entry (IEEE), or none (Nature) | `see [1], also [2]` | `see #box[#cite(…), also #cite(…)]` | "also" in the citation; "see" as a word of the sentence, for nothing tells it from one |

From Word all of them come back in the citation: the words are in the link to the entry.

**Citations in Word and PowerPoint.** `decker_typeset::works` prints the citations of the whole text and the list of
references with hayagriva, the library Typst uses, and puts the words and the pages where `write/citations.rs` puts them:
change both together. `cited.rs` falls back on a plain form for an entry that is in no bibliography, and for a style that
prints notes. In the Word file, what is between two entries is a link to the second, and the bookmarks have the order
of the list, so the import knows that `[1]–[4]` cites four entries.

What all of them share:

- **An exporter is a function from a document to text or bytes** (`write`), and a
  second one that also puts the result and its companions (pictures, bibliography) in a
  place (`export`). An importer is the reverse: `read` gives a document from text or
  bytes, `import` writes it as a folder.
- **Nothing is lost silently.** What a format cannot say, or what was not understood in
  a file, is a `Diagnostic` with a code (`latex.unknown-command`, `docx.formula`…) and a
  place. The terminal prints them; Write lists them after an export or an import.
- **An imported document always typesets.** An importer that cannot convert a formula
  or a table writes something that stands for it and says so; it never gives a document
  the typesetter refuses.
- **Round trips are tests.** Each importer has tests that write a document with the
  matching exporter and read it back; the documentation of each `from_…` module lists
  what does not come back and why.

The ways in from outside are few: `decker_convert::import` (which tells the format by
the ending of the file) is called by `decker import` and by the host (`Call::Import`);
the exporters are called by `decker export` and by the host (`Call::Export`). A
`.pptx` file is a presentation, not a document: `SourceFormat::is_presentation` says
so, `import` refuses it, and `decker_convert::import_presentation` reads it into a
folder with `presentation.toml` (`decker import talk.pptx`; `decker export talk --to
powerpoint` goes the other way).

Two things are particular to Word, because Word is where co-authors are:

- Tracked changes and comments go out and come back as Word's own.
- A Word file cannot name a bibliography file, and its bookmarks cannot be spelled as
  labels are. The export keeps both in a small part of its own inside the file
  (`docx/kept.rs`), which Word carries along when it saves, and the importer reads it
  (`from_docx/kept.rs`).

Charts and SmartArt are the same parts in a Word and in a PowerPoint file, so one code reads
both (`from_pptx/charts/`, `from_pptx/smartart.rs`). A chart becomes the source of a Typst element
drawn by cetz-plot, its numbers in a table at the top; a SmartArt diagram becomes the shapes
Office drew it with last, which the file holds. In a document each is a drawing
(`figures/chart1.drawing`). Shapes, not a picture: a person who imports a file goes on
working on it. On a slide, a color of SmartArt that the file
names as the theme's own stays one (its words, most often; Office writes the fills with a change of
hue, which makes them fixed). Charts, and all that comes from Word, have fixed colors. The worksheet behind a
chart is not kept.

The kinds of charts of Office 2016 (waterfall, funnel, histogram, Pareto, boxes, treemap, sunburst) are in another format
(`cx:chartSpace`, `charts/newer.rs`), and cetz-plot has none of them: the Typst that draws them is in `charts/newer/`, written
after the numbers.

Shapes drawn in Word are DrawingML around words of Word: `from_docx/shapes.rs` writes them again as the shapes of a slide, and the
PowerPoint importer reads them. Those that float beside one paragraph, placed from the same edges, are one drawing. Text boxes
alone, with or without pictures, are not: their paragraphs, a caption most often, are text of the document.

Pictures of Windows (EMF, WMF) are lists of the calls that drew them. `metafile/` plays them on a canvas that writes SVG:
lines, curves, shapes, paths, words, bitmaps, clips. What it does not draw is said (`docx.metafile`, `pptx.metafile`).

### Drawings in LaTeX

A figure drawn in LaTeX (TikZ) keeps its source (`drawings/drawing-1.tex`) and names the PDF of it. The export to LaTeX makes that PDF when it is
missing and the computer has a pdfLaTeX (`tikz.rs`), in the export and in the document, whose pages then show it. The source may come from
anybody, and TeX is a programming language, so the person is asked first, once for each document: "Typeset the LaTeX drawings with the LaTeX of this computer?"
The command line does it with `--typeset-drawings` only; a script or an assistant cannot ask for it, and is told what was left out.

LaTeX then runs in a folder of its own, starts no program, writes nothing outside, gets few variables of the environment, and is stopped after a minute or
128 MB. It notes each file it opens, and when one is neither the document's nor its own there is no PDF.

### Files from anybody

What a file may ask for. Past a limit it is refused, or the part of it left out, and that is said; no limit is near what people write.

| What | At most |
|---|---|
| A Word or PowerPoint file | 1 GB unpacked, 65,536 parts; in a part 10 million elements, 1,000 in one another, with 1,000 attributes each |
| A `.dkw` or `.dks` | 200 times its size unpacked (256 MB for a small one), 2 million files and folders, 64 folders in one another |
| Any other file read | 512 MB; files put in by `\input` or `#include`: 32 MB in all, 20 in one another |
| A table | 1,000 columns, 2 million cells |
| LaTeX macros | 100,000 uses, 200,000 pieces of text and 20 more for each of the source |
| Formulas, groups and lists in one another | 100 in LaTeX, 128 in a web page, 2,000 in Typst |
| An EMF or WMF | 48 million pixels in all, 16 million in a bitmap |
| A chart | 20,000 values |

A file named by a source is looked for in its folder, and in the two above when it is of a kind papers are made of (a figure, a
bibliography): never by a whole path, and a link counts for where it leads. An export takes the files of the document by the same
rule (`files.rs`). The [audit](../audits/2026-12-files-from-anybody.md) says what each limit stops.

The way back (`pptx/charts.rs`, `pptx/typst.rs`): a Typst element goes in a PowerPoint file as

| Element | In the file | Read again |
|---|---|---|
| a chart: its source has the form decker gives it, whatever its lists hold | a chart (`c:chartSpace`) with a small workbook, so that **Edit Data** works | the same source when PowerPoint left the chart alone, else a new one from what it says now |
| a chart changed by hand under its lists, turned, or without a number | a picture | the same source |
| any other: a plot, a diagram | a picture (SVG, with a PNG for older programs) | the same source |
| one Typst refuses | a dashed box, with a warning that says why | the same source |

`from_pptx/charts/source.rs` reads a chart from its source. It is sure of itself by a comparison: the chart it read is written as
a source again, and the two must draw the same. Office places the marks of an axis and the legend its own way. The frame of
the chart holds the source in an extension (`urn:decker:chart-source`); that of a picture is its description. A Typst element
revealed step by step comes whole, with a warning, and one that cites an entry is refused: it is drawn alone.

The LaTeX importer is checked on real papers: `kit/tests/arxiv/` holds the list of
papers, the results of the code the Kit replaces, and `run.sh`, which makes the same
table with the Kit. That run is [by hand](../building.md#real-papers-by-hand); the shapes that once failed in it are in
`kit/tests/outside/papers/`, which the tests read.
