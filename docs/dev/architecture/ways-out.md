# Where content leaves decker

A part with a tag is not for everyone ([Editions](editions.md) has the model). This is every way something of a document or a
presentation can reach another person or program, and what happens there to the parts an edition leaves out.

The test `decker-host/tests/ways_out.rs` reads the tables of what the windows ask for, and `decker/tests/ways_out.rs`
those of the command line. Each puts a secret word in each kind of content of a tagged
part, makes every file marked **Left out**, and looks for the words in it: the formula, the caption, the alt text, the outline
of a PDF, the comment, the entry of the bibliography. A new export needs a line here, and the test fails until it has a line there too.

An exporter cannot forget the edition by mistake: it takes a `Printed<Document>` or a `Printed<Presentation>`, which is
made from the edition with the hidden parts already gone. The top of `decker-doc/src/edition/printed.rs` says how
to write a new one.

- **Left out**: nothing of it is there.
- **Everything**: it is all there, by nature. The person has to know.
- **Open**: not decided yet.

## Documents

| Way out | Tagged parts | Why |
|---|---|---|
| PDF | Left out | words, outline, alt text, metadata, attachments |
| PDF of a chapter | Left out | also what another chapter would tell |
| Word | Left out | |
| Word, a chapter | Left out | |
| LaTeX | Left out | the `.bib` file and the names of the pictures too |
| LaTeX, a chapter | Left out | |
| Typst project | Left out | |
| Typst project, a chapter | Left out | |
| Markdown for pandoc | Left out | |
| Clipboard | Left out | what the edition viewed dims, unless nothing else is selected; everything while no edition is viewed, and when cutting |
| Source panel | Left out | of the Typst and LaTeX sources, when an edition is viewed; that of decker is the file itself, which has everything, and the panel says so |

## Documents, at the command line

| Way out | Tagged parts | Why |
|---|---|---|
| `decker typeset` | Left out | |
| `decker typeset --chapter` | Left out | the chapter built alone too |
| `decker typeset --typst` | Left out | |
| `decker export` | Left out | each format, for the whole and for a chapter |

## Presentations

| Way out | Tagged parts | Why |
|---|---|---|
| PDF | Left out | whatever its pages are: a slide, a click, several slides, a slide with its notes |
| PowerPoint | Left out | a hidden slide is one anybody can show: only *Every slide* writes those that are not in the talk |
| Typst project | Left out | |
| Pictures | Left out | |
| Presenting | Left out | the slides and the notes of decker Talk; tested in `decker-host/tests/editions.rs` |
| Clipboard | Left out | the slides that the edition viewed has not, unless no other is selected; everything while no edition is viewed, and when cutting |
| Source panel | Left out | of the Typst source, when an edition is viewed; that of decker is the file itself, and the panel says so |

## Presentations, at the command line

| Way out | Tagged parts | Why |
|---|---|---|
| `decker typeset` | Left out | each form, and the file of notes |
| `decker typeset --typst` | Left out | |
| `decker export` | Left out | each format |

## Both

| Way out | Tagged parts | Why |
|---|---|---|
| The `.dkw` or `.dks` file, or the folder | Everything | it is the document itself, with its versions |
| Sharing, and the history of versions | Everything | those who write together have it all |
| Files of values | Everything | they are beside the document, and a value has no tag |
| Python, and assistants through MCP | Everything | they read the document with its tags |
| `decker.typ`, a template of one's own, LaTeX definitions | Everything | code is copied as it is written, its comments too |
| Reusing slides and copying questions | Everything | the tags go with them |
| The copied diagnostics | Left out | they have no word of the document: what is quoted is replaced by its length (`diagnosis/private.rs`) |
