# Chapters in files of their own

How a thesis is kept as a main document and one file per chapter, how a chapter opens alone, and what this changes in
the model, the files, the versions and the sharing. **It is built** (December 2026): see
[what is there](#in-what-order).

The decision everything follows from: **the files are how a document is kept, not what it is.** In memory a document
stays one list of blocks, whole. A heading knows that its chapter is kept in a file. Reading joins the files, saving
splits them. So numbers, references, search, tracked changes, exports, macros and assistants work on a thesis in files
as they do today, and are not told.

## What a person sees

- **Edit, Keep chapters in files** puts each chapter of the document in `chapters/`. The same command puts them back.
  The menu of a chapter in the outline does it for one, and so does the panel of its heading, where the file can be
  renamed. A sheet in the outline shows which chapters have a file; the Source panel says the file of what the cursor
  is in.
- The main document opens whole, as today.
- **Open chapter alone**, in the outline, opens one in a window of its own. So does opening `chapters/tank.md`. The
  window shows its pages alone, with the numbers it has in the thesis, and opens in the time of a short paper.
- An export is always of the whole. In the window of a chapter the PDF options also offer **Chapter only**: its pages,
  taken from the whole.
- Two people who write two chapters change two files.

## On the disk

```text
thesis/
  document.md          the title block, the layout, what comes before the first chapter, the list of the chapters
  chapters/tank.md     one chapter
  chapters/theory.md
  chapters/.places     on which page each chapter starts (see "The numbers of the others")
  references.bib       shared by all, as the notations, the definitions, the fonts and the figures are
```

A `.dkw` holds the same folder. In `document.md` a chapter is one line and its end:

```markdown
::: {.chapter file="chapters/tank.md"}
:::
```

Pandoc reads it as an empty division and goes on. `chapters/tank.md`:

```markdown
+++
main = "../document.md"
+++

# The tank {#sec:tank}

The tank is 30 m long.
```

| Rule | Why |
|---|---|
| A file holds one chapter: from its heading of level 1 to the next one. The lists that close the document (bibliography, index) stay in `document.md` | nobody has to say where a file ends. It is what `\include` expects |
| Chapters in files and chapters in `document.md` can be mixed | one can start with a single chapter |
| It also works in a paper whose level 1 is a section | nothing in the rule asks for chapters |
| The header of a chapter holds `main`, and its comments. Anything else in it is refused | the title block and the layout have one place |
| Names of pictures start from the folder of the main document, as in LaTeX | a paragraph can move to another chapter and keep its figure |
| Comments are numbered from 1 in each chapter file; the whole gives them the numbers after those of `document.md` | two people can both add the first comment of their chapter |
| A comment on passages of two files is in both, and is one again when they are read, with the replies of each. It is known by what was said, by whom and when; one without a date, written by hand, becomes two | a second title typed in a chapter sends the rest of its text to `document.md`, comments included |
| A chapter written inside its division of `document.md` stays there, and its file is not read | nothing typed by hand is lost |
| An empty file is a chapter with an empty title | somebody is about to write it |
| What `document.md` has after a chapter, before the next title, is of that chapter: the next save puts it in its file | the document has no other place for it |
| A file with a second heading of level 1 gives that one to `document.md`; one without a heading gets an empty one | one chapter per file, and what a file holds stays in it |
| A name stays in the folder, ends in `.md`, has no `..`, and does not go through a link out of the folder. Another is refused | a document that comes by mail must not read or write elsewhere |
| A new file takes its name from the label or the title, with `-2` when it is taken, capitals or not. A new title does not rename it | the history of a file stays readable |

A `.dkw` whose document has chapter files says `decker-file 2` instead of 1, so that an older decker refuses it rather
than show empty chapters. The others stay at 1.

## The model

In `decker-doc`:

```rust
pub struct Heading {
    // level, text, numbered, appendix, and:
    /// The file its chapter is kept in, from the folder of the document. Only a heading of level 1 has one.
    pub file: Option<String>,
}

/// chapter_files.rs
pub struct ChapterFile<'a> { pub file: &'a str, pub blocks: Range<usize>, pub unread: bool }
impl Document { pub fn chapter_files(&self) -> Vec<ChapterFile<'_>> }

/// format/files.rs
pub struct Texts { pub main: String, pub chapters: Vec<(String, String)> }
pub fn write_files(document: &Document) -> Result<Texts, FormatError>;
pub fn join(main: &str, read: impl FnMut(&str) -> Result<String, ChapterFault>) -> Joined; // the text, and what is wrong with a file
```

- **On the heading, not on each block.** A paragraph typed, moved or pasted needs no care: it is in the file of the
  chapter it is in. Deleting the heading puts what follows in the chapter before, on the page and in the files alike.
  Undo gives all back, since the field is changed by the operations that exist.
- **One text for the whole too.** `format::write` gives the *joined* text: the same division, with the chapter inside
  it. `format::read` reads it. It is the text of the Source panel, of the recovery copy, of the comparison of versions
  and of what the assistants read. `write_files` cuts it, `join` puts it together, and both are tested one against the
  other on every sample.
- **A chapter that could not be read** is a title in the document, "Chapter not read: chapters/tank.md". Known by these
  words, it is written back as the empty division it was, and its file is not among those to write.
- **A chapter file that forgets to close a block** (code, a division) would take in the chapters after it. `join` then
  reads it alone and puts in what it says, closed.
- **Merging** gives the same number to the same comment on the three sides, known by what was said, by whom and when.
  The file of a chapter is merged apart from its heading: a title corrected in Word leaves the chapter in its file.
- A copied heading loses its file. Should two have the same all the same, the second is written in `document.md` and
  **Problems** says so: a chapter is never written over another.
- Commands: `KeepInFiles { chapters: Vec<BlockId> }`, `KeepInMain { chapters }`, `RenameChapterFile { chapter, file }`.
  An empty list means all the
  chapters. They change nothing on the disk until the document is saved. A chapter that was not read is not put in the
  main file: its text is not there to be put. `Document::chapters_kept` counts them for the tick of the command.

## Saving, and the promises

[What is promised](files.md#what-is-promised) holds for the set of files. What changes for a save (`on_disk/save.rs`) and for a file someone else
wrote (`open/outside.rs`):

| Moment | What is done |
|---|---|
| Save | the text of each file is compared with the one last read or written, and only those that differ are written |
| A save of several files | the recovery copy, whole, is written first. Then the chapters, then `document.md`, then the files no longer named go. The copy goes last: a crash between two files offers the work back |
| A file no longer named | it is removed only when it still holds what decker wrote. Otherwise it stays, and the person is told |
| Someone else changed a chapter that has no unsaved work here | that chapter alone is read again, also with unsaved work in another |
| Someone else changed a chapter that has unsaved work here | the question of today, which names the chapter. "Reload from disk" reads that chapter again (`Call::ReloadChapters`), and the unsaved work of the others stays |
| Someone else changed `document.md` | it is read again when its own text has no unsaved work here, chapters with unsaved work or not. Otherwise the question of today. Until it is answered no chapter is saved: their `document.md` may no longer name it, and the work would be in a file nobody reads |
| A chapter file is missing or cannot be read | the document opens. The chapter shows "Chapter not read" and the name of its file, **Problems** says so, and **its file is never written** until it is there again or the chapter is deleted. One exception: unsaved work that is taken back has the text of the chapter, and makes a file that is gone again |
| A new chapter whose file name is in the folder already | the command takes another name (`-2`). Should the file come later, the save is refused and says which |
| A file that is a link out of the folder | it is neither read nor written: the chapter is one that cannot be read |
| Save as, `.dkw` to folder and back | they copy the folder. The unsaved chapters go with it, as a list of `CopiedText`, and the files no chapter has any more stay out of the copy |

Undo still ends at a reload for the chapter that was read again; it goes on for the others (`history/follow.rs`).
The code is in `on_disk.rs` and `open/outside.rs` of `decker-session`.

## A chapter alone

`OpenDocument` opens the whole, or one chapter (`open/alone.rs` of `decker-session`). `ChapterAt` finds the document of
a file from its header, or from the folders above when it has none. In the second case the files are all read, then the
chapter is cut out (`Document::cut_out`), and:

- its document has the title block and the layout of the main one, to be read only, and the blocks of the chapter;
- it saves one file, and its recovery copy is kept on this computer as that of the whole is (`kept/`, see
  [files.md](files.md));
- notations, bibliography, macros and spelling are those of the folder, and can be changed there. The window of the
  main document sees that as it sees any change outside, and so with the chapter;
- the list after **@** offers the labels of the whole. A label is checked against all, and renaming one that other
  chapters use asks to be done in the main document;
- a second heading of level 1 in the file is shown with the chapter, and written with it;
- `.dkw`: a chapter in it has a path, `thesis.dkw/chapters/tank.md`. The windows of one program share the lock and the
  working folder, which goes when the last of them closes, and each save packs it. Another program is refused, as today;
- unsaved work of the window of a chapter is offered when that chapter is opened again. The main document does not show
  it, and **Problems** says which chapter has some.

**The windows.** That of a chapter is one more window of the program that has the main document
(`apps/documents.rs` of `decker`): a chapter that has a window comes to the front. Each has a session of its own; they
meet on the disk, as two people would. So the chapter is read from its file: with unsaved work in the main document,
the person is asked to save first. A window that closes closes its sessions, and the others go on.

**What is made from there** is of the whole document (`OpenDocument::whole`): read again from the files, with the
chapter as its window has it, saved or not, and what other windows have not saved left out. A PDF of the chapter only is
the same pages, those it is on kept (`PdfChoices::chapter`). It is not made from the pages of the window, where links to
other chapters lead nowhere.

**What is refused**, and offered in the main document only: the title block, the layout, tracking, number on demand, the
files of the chapters; Save as; Receive changes and Merge from Word, which change every chapter and are looked at as
one.

**The numbers of the others.** Agreed was a small file with all the numbers of the last whole build. It is less than
that, since decker now counts by itself what Typst counts ([numbers that wait](typing.md#numbers-that-wait), compared
letter by letter in every layout):

| | From | Out of date |
|---|---|---|
| Sections, formulas, figures, tables, theorems; the order of the works cited; labels and captions | the other chapter files, read at the opening (they are not typeset) and when they change | never, but for what others have not saved |
| The first page of each chapter, the pages of its labels, the lines numbered before it | `chapters/.places`, written when the main document shows what is saved | until the main document is next open |

The file also has the pages of the last PDFs that `decker typeset` made, one for each edition with its values, up to four.
The first chapter can be longer in one edition than in another, and then the next one starts elsewhere. So `--chapter`
lays out the chapter alone for an edition among those; for another one it lays out the whole, and remembers it.

Without `.places` the chapter starts on page 1 and a reference to a page elsewhere prints "•". The file can be deleted,
goes in the `.dkw`, where it does not count as unsaved work, and stays out of the versions, where it would make a
conflict each time.

For the typesetter (`Options::alone`): the counters start where the chapter starts, a reference out of the chapter is
its number as text, and the works cited before it are cited unseen, so that Typst gives "[12]" to the twelfth. A test
compares the pages of each chapter alone with those of the whole, as `parts.rs` does. The bibliography is not printed.
The lines, when they are numbered, go on from the number in `.places` (Typst has no counter of them to read: the
numbers printed are counted, `line_numbers.rs`). A document with a Typst template of its own has it alone too: the
template prints the title block and nobody else knows where, so the chapter is put on the page after, and the pages
before are dropped. A template that puts the text in a box has no such page, and is left out.

**In the main document there is nothing to add for "this chapter only".** It is typeset by parts already, and with
[Number on demand](typing.md#numbers-that-wait) the others are left alone.

## Versions and sharing

A version stays the whole folder. What reads *the* text of a document reads the joined one:

| | Today | With chapter files |
|---|---|---|
| Compare with a version | the text of `document.md` | the files of that version, joined. A version from before the split compares too: the blocks are the same |
| Restore | the folder | the same. From the window of a chapter, that chapter's file only |
| Receive | merges `document.md` by blocks, copies other files | merges the joined texts the same way (`text_in` of `decker-host/src/versions.rs`), so a paragraph they moved to another chapter follows. `Versions::their_files` leaves alone every file that is a chapter on either side |
| Receive a version that lacks one of its chapter files | | refused, with the name of the file: merged, the chapter would seem emptied by them |
| Conflicts | counted | counted, with the files of the chapters they are in |
| Which side keeps a chapter in a file | | theirs if they changed it, apart from the rest of the heading. It is not a tracked change: nothing printed differs |
| Send, Receive in the window of a chapter | | not offered: what comes is to be accepted or rejected in every chapter, so it is done in the main document |

With plain git, two people in two chapters never meet: that is the case it is made for.

## The other formats, Python, assistants

- **LaTeX, import.** `\include{tank}` whose file starts a `\chapter` (or a `\section` in a class without chapters)
  becomes a chapter file of the same name. A file with several is one file for each. One without any, and `\input`, are
  put in place as before. `\includeonly` is noted in the report: all chapters are read.
- **LaTeX, export.** `main.tex` with `\include{chapters/tank}` (`\input` in a class without chapters, where `\include`
  would start a page), and one `.tex` for each. From the window of a chapter, `\includeonly{chapters/tank}` is written
  too, in a line of its own that says what to remove. Each file starts with `% !TeX root`, for the editors that
  typeset from it.
- **Typst, export.** `main.typ` with `#include "chapters/tank.typ"`, and one `.typ` for each, which imports the names it
  uses. The pages are compared with decker's own, as for any export: when they are only the same in one file, one file
  is written, and the report says so (`typst.one-file`).
- **Typst, import.** `#include` of a file that starts with a heading 1 becomes a chapter file of the same name.
- **Word, pandoc, Markdown, PDF**: the whole, as today. Word asks nothing on import: the command splits it after.
- **A name for a chapter** is taken the same way everywhere (`Document::chapter_file_named`): its file
  (`chapters/tank.md`), the name of the file (`tank`), or the label of its heading.
- **Command line**: `decker typeset thesis --chapter tank`; the path of a chapter file, `thesis/chapters/tank.md`, does
  the same. `decker check` covers the files, `decker info` shows them.
- **Python**: `doc.chapters` (title, file, blocks), `doc.keep_in_files()`, `doc.keep_in_main()`,
  `decker.open("thesis", chapter="tank")`, `export_pdf(chapter="tank")`.
- **Assistants**: `chapter` in `open_document`, which answers with the path of the chapter, and in the PDF options of
  `export`; the file beside each chapter in `outline`; the edit `keep_chapters`. A chapter whose header names a document
  outside the folders given is asked about, since that document is read with it.
- A window looks at its files when nothing was asked for half a second. An assistant's tool and a read in Python have
  them looked at first (`Call::LookOutside`): a chapter just saved is in the whole that is read next. In Python a block
  read before says what was read then, unless the script itself saved something since.
- Python and assistants find the path to open with `Call::ChapterPath`. A draft of a chapter alone that changes what is
  of the whole document is refused (`OpenDocument::take_draft`), as the commands are.

## What it costs

- A thesis of 300 pages is some 1 MB of text, read in a few hundredths of a second (to be measured): the main document
  opens as today. What a chapter alone saves is typesetting: about 30 pages instead of 300, and the memory with them.
- The session looks at one date more per chapter each second.
- An estimate: some 2000 lines with their tests, of which half in `decker-doc` and `decker-session`.

## In what order

1. **The model and the text**: the field, `chapter_files`, `write_files`, `join`, the commands, their tests. *Built.*
2. **The disk**: saving, looking outside, recovery, missing files, `.dkw`, versions and sharing. The tests of the
   promises run again with chapters in files. *Built.*
3. **The main window**: the commands, the outline, Problems, the manual. *Built. Useful by itself from here.*
4. **A chapter alone**: the scope, the numbers, `.places`, the window. *Built.*
5. **LaTeX and Typst, the command line, Python, assistants.** *Built.*

## What was chosen

| | Question | Chosen |
|---|---|---|
| 1 | The numbers of the others: all from a small file, or counted from the files with only the pages kept? | counted: they are right after an import, after receiving, and before any build |
| 2 | One chapter per file, always? | yes. A file with two would need an end that somebody writes |
| 3 | Names of pictures from the main folder, though other Markdown editors look beside the file? | from the main folder, as LaTeX does |
| 4 | Chapters as files of a folder, or as `.dkw` files too? | files of a folder, and packed together in one `.dkw`. A `.dkw` per chapter would have a bibliography and versions of its own |
| 5 | Can the title block and the layout be changed from the window of a chapter? | no: they are the thesis's. The window says where to do it |
| 6 | Should a new document of the Thesis layout start with its chapters in files? | no: one command does it when wanted |
