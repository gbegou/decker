# From a key to the page

What happens between a key press and the page that changes, and the four parts it goes through: the window,
the host, the session, the typesetter. Read this page first: the rest of decker is made the same way.

## The path of an edit

What happens when a letter is typed in decker Write, with the file to open at each step:

| | Step | Where |
|---|---|---|
| 1 | A hidden text field over the page receives the letter | `ui/src/parts/Pages.svelte` |
| 2 | The window sends `Input::Type("a")` | `ui/src/document/open.svelte.ts` (`input`), `ui/src/backend/` |
| 3 | The host finds the session it is for | `decker-host/src/host.rs` |
| 4 | The session's thread takes it from its queue | `decker-session/src/worker.rs` |
| 5 | It becomes a command, at the selection | `decker-session/src/open/input.rs` |
| 6 | The command makes operations and applies them | `decker-doc/src/edit/typing.rs`, `operation.rs` |
| 7 | A short document is typeset again; in a long one, only the paragraph, put on the page it was on | `decker-typeset/src/typeset.rs`; `echo/` |
| 8 | What changed goes to the window | `decker-session/src/view.rs`, `Event::Delta`; `Event::Echo` |
| 9 | The window draws it, then the caret | `ui/src/document/sheet.ts`, `ui/src/parts/Pages.svelte` |
| 10 | After a pause, a long document is typeset whole on another thread, and its pages sent | `decker-session/src/typesetting.rs`, `whole.rs` |

To see it happen, switch on the [debug mode](../diagnosing.md): the log has a line for each of these steps.

In more detail:

1. The window sends what the person did, as it is: `Request::Input(Input::Type("a"))`.
   It does not know what the key means.
2. The app passes it to the **session** of that file (`decker-session`), which puts it
   in the queue of the session's thread and returns at once.
3. On its thread, the session works out what the input means where the selection is
   (`open/input`): here, the command `Command::Insert`. The command (`decker-doc`)
   builds **operations** and applies them; what undoes them goes on the undo stack
   (letters typed in a row share one step). The revision number of the document goes up
   by one, and the caret moves after the letter.
4. When its queue is empty, the session shows what changed. Three keys pressed while it was
   busy are shown once. A document of up to three pages is typeset (`decker-typeset`, below)
   and checked; a longer one is [shown in two steps](#a-long-document-in-two-steps).
5. The session sends an `Event::Delta`: the pages that changed, the diagnostics, the
   word count, whether the document is modified, with the revision number they belong
   to; then an `Event::Shown`: where to draw the caret and the selection on those
   pages.
6. The window draws the delta. If it carries an older revision than one already shown,
   it is ignored.

## A long document, in two steps

Typesetting a hundred pages takes longer than the time between two keys, and nearly all of it is about
what the key does not change. So the work is split in two:

1. **The echo**, a few hundredths of a second whatever the length (`decker-typeset/src/echo/`). The
   blocks that changed are typeset alone, exactly as in the document (same width, same fonts, the
   numbers they had), and put on the pages last typeset, where they were; what is under them on the page
   moves. The session sends an `Event::Echo`: for each page touched, how to cut the picture the window
   already has (**pieces**) and what to draw over it (**strips**, small pictures). The caret comes from
   the same calculation. The window changes nothing on the screen until every strip is ready, then
   everything at once (`ui/src/document/sheet.ts`).
2. **The whole**, 250 ms after the last key, or 2 s after the first when the keys keep coming
   (`decker-session/src/typesetting.rs`). It runs on a thread of its own, on a copy of the document
   (`whole.rs`), while the session goes on answering. It settles what an echo leaves: a line that must go
   to the next page, the numbers of the formulas after a new one, the table of contents. If the document
   changed meanwhile, the echo is made again on the new pages and one more whole follows: work is never
   piled up. When the pages show the document as it is, an `Event::Delta` carries them with the problems,
   the counts and the misspelt words.

An echo is always made from pages typeset whole and the document as it is, never from another echo, so
mistakes do not add up. What it cannot show (the layout, a page break, the text of a note, a document with
line numbers or a template of its own) has none: the whole starts at once.

**What reads the pages waits for the whole.** `Session::settle` typesets the document as it is on
the spot, or waits for the run that is going on when it is of the same document; the export to PDF and the scripts go
through it. `SlideSession::settle` does the same for a presentation. An echo is only ever a drawing on the screen.

**So do clicks and the keys that go by lines.** Home, End and the arrows up and down ask the pages where a line ends, a
click asks which letter is there, and the letters
typed just before may not be on them. The session keeps the revision its pages show (`View::lines`, `SlideView::is_placed`).
When it is not that of the text, the thread shows the letters first (`know_lines` in `worker/pages.rs`): an echo or the slide
alone, else the whole, which it waits for. What was asked meanwhile stays in the queue behind the key. When Typst
refuses the text, the keys go by the ends of the text and to the texts beside it.

**The end of a line that goes on.** The place after its last space is where the next line starts, so End stops before that
space. Where a word is cut there is no space: End goes between the two halves, and the session remembers that the
caret belongs to the line above (`line_end`), until the next key.

**The whole starts from the pages before** (`typeset_after`): the source keeps the numbers Typst knows its
parts by, the labels do not depend on what comes before them, and the layout starts from the numbers of
the last one (`compile.rs`), so that Typst finds again what it did. The result is that of a typesetting
from nothing: `tests/after.rs` compares the pages and the PDF byte for byte.

**A long document with chapters is typeset by parts** ([below](#a-long-document-by-parts)).

**Opening** works the same way: the first pages (some 9000 letters) are typeset alone and shown, and can be
typed in, while the whole is being typeset (`OpenDocument::preview`). When the person goes elsewhere before the whole
has come (a click in the outline, a search), the pages around that place are typeset alone in the same way and take the
place of the first ones (`open/stretch.rs`), with the numbers and references they have in the whole; only their page
numbers count from 1. The window keeps them where they are on the screen when all the pages come (`Pages.svelte`).

**Going on where it was left.** A document always opens at its start. When it was closed (or last saved) with the caret
in a section, `ContinueLine.svelte` offers that section over the pages, until a key or a scroll. The place is kept on
this computer (`decker-container/src/left_at.rs`), said by the title of the section and how many blocks after it
(`decker-session/src/open/left_at.rs`): the ids are new at each opening. Nothing is offered when the section is gone, on
a single page, or for a document that was renamed since. A caret still at the start leaves the place of before as it is.
It follows the caret, not the scroll: who only reads, and clicks nowhere, is not followed.

**Closing** a document has Typst forget what it remembers of it, unless another open document may use it
(`decker-typeset/src/memory.rs`).

**Only the pages on the screen have a picture.** The window says which it shows (`Call::Look`); the size of
the others is told (`Delta::blank`), and their picture comes when they are looked at (`Event::Pages`).

### Pictures on the pages

The web view of Linux drops the thin lines of a photo or a plot drawn far smaller than it is. `Call::Look` therefore says
also how many pixels of the screen a point of the page takes (`scale`, zoom and dense screens included), and the session
sends each page with its photos and plots made for that (`ShownSize` in `decker-session/src/view.rs`, which uses
`decker-typeset/src/small.rs` as the [views of slides](stage.md) do). The `scale` goes up by doubling
(`pictureScale` in `ui/src/slides/width.ts`): most steps of the zoom ask nothing. When it changes, the pages with
pictures are sent again as they are looked at, and the one before stays until then. What is sent for a key, the strips
of an echo, is made for the same size.

A PDF, a print and an export never see these pictures: they are made from the document and its files.

How long all this takes, and how to measure it: [speed](../speed.md).

## A long document, by parts

A chapter starts a page, so its pages depend on the other chapters by numbers and places only. From some 20
pages, the whole is typeset by **parts** (`decker-typeset/src/parts/`): a part is a chapter, or a few when they are
short, and is a source of its own for Typst.

1. The writer notes where the source can be cut (`Written::chapters`). `cut.rs` makes the parts: the start of the
   source, the rules in force there (the pages of the main matter, the letters of the appendices), then the
   chapters as they are written.
2. Each part is laid out against one **table** of the numbers and places of all of them, which is what Typst
   calls its introspector. Typst notes what each layout read in it.
3. After a key, the part it is in is laid out until the table suits it. The others are only asked whether what
   they read still holds. Those for which it does not are laid out again, all at once, on all the processors.
4. Meanwhile the pages are sent as they are (`Early`): the chapter in hand is right, page breaks included, and
   the others still have their old numbers. The window gets them as an echo, and the document does not count as
   typeset: an export waits for the last step.
5. When the table suits every part, it is the table the whole document has, and the pages are the same:
   `tests/parts.rs` compares them, drawing by drawing, the place of every letter, and the PDF byte for byte.

**The table says no more than is asked.** A query gives whole elements, so a letter typed in a title would have every
chapter that counts the titles laid out again. The table has the elements of the other parts without their words (but for the titles that the part prints in a
reference, `titles_of` in `parts/cut.rs`), and
without the formulas in a sentence, which are not counted (`bare` in `table.rs`). The words of titles and captions are
there only for the parts that print them: all of them for a table of contents, those of the chapters for a running head. Citations
are left whole: each depends on all the others, so a new one has every chapter that cites laid out again.

**A chapter is not told of what cannot change it** (`apart.rs`). When formulas, or figures and tables, are numbered by
chapter, a part is told only of those of the parts it names a label of, and of the part before when its own first title has no
number, since its numbers then go on. Otherwise a formula added in chapter 5 would have chapter 2 laid out again, to find
the same numbers. Lists have everything. When in doubt a part is told: that costs time, the contrary a wrong number.

**The places are read by part too** (`geometry/by_part.rs`): what was read of a part is kept with it, and serves until
its pages or its texts change.

What comes after sees one document. A place in a part leads back to the one source (`Cut::whole`), so
`echo` and the setting aside of a block Typst refuses do not know about parts.

| Typeset as one source | Why |
|---|---|
| a document without chapters, or shorter | nothing to cut, or nothing to gain |
| a document with a template of its own, or raw Typst with `#set`, `#show`, `#let`, a page break, the page counter | it may act on the chapters after it |
| a document whose parts do not settle in five rounds, or have an error that is in no block | it is not tried by parts again until it is opened again |
| `decker typeset`, `decker check` | they typeset once: nothing to gain, and a run by Typst alone is the reference |

**A PDF is made of the parts** (`parts/linked.rs`): nothing is typeset again. Typst names each element after what it
is and how many like it come before, in one source; two parts can give the same name to two things, and a link from
one to the other leads to a name of the table. So each element is given a name of its own on a copy of the pages, and
the links the same names; then Typst writes the file from them as from its own. The file is the one a whole run gives,
byte for byte: links, outline, page labels, tags, title. If a link led nowhere, the document would be typeset whole
instead (`PdfError::Unlinked`).

There is no setting: `ByParts` in `Options` is chosen by the session.

All that depends on how Typst works inside is in `parts/table.rs` and `parts/linked.rs`, whose first lines list it:
[what to check at an upgrade](../recipes.md#move-to-a-new-version-of-typst).

## Numbers that wait

A document can say that its numbers are updated when somebody asks (`Metadata::numbers_on_demand`, in the header of the
file). Typst counts sections, formulas, figures, tables, code and theorems itself, and every page that prints a number
depends on the count. When they wait, they are not counted: the writer gives each as text.

| Who | What it does |
|---|---|
| `decker-doc/src/numbers.rs` | counts, as Typst does: the same walker gives the numbers to the Word export and the list after **@** |
| `decker-session/src/open/numbers.rs` | keeps the numbers of the last update, with each job; knows when an update is asked and when its pages came |
| `decker-typeset/src/write/held.rs` | writes them: the number of the last update for a block that was there, `•` for a new one, the same in the references |
| `template/decker.typ` | takes a number where it would count (`held`, `number:`) |

- They go by the id of the block, so what moves or is undone keeps its number.
- They are not saved. A document that is opened has the right ones.
- **An update** (`Request::UpdateNumbers`, **F9**) typesets at once with the numbers of the document as it is. The
  file still has them as text: `tests/held.rs` compares with what Typst counts, in every layout of the kit, letter by
  letter.
- **An export** never has old ones: the host asks for an update first, and `OpenDocument::pdf` typesets anew when
  numbers still wait.
- **With parts** nothing is written as text. The parts that were edited are laid out until the table suits them, the
  others are left as they are (`Cutting::hold`), and the update is the step that was put off. A document whose chapters
  are short is cut from the first chapter on, which it is not otherwise.
- Footnotes, pages and citations are still counted by Typst.

**What it saves**, in milliseconds until all that does not wait is right. The 250 ms of the wait after a key are in it.

| | | Letter | New section | Numbered formula | Citation | Update |
|---|---|---|---|---|---|---|
| 175 pages, no chapters | numbers follow | 840 | 2500 | 2270 | 2380 | – |
| | numbers wait | 880 | 1350 | 1350 | 2060 | 400 to 3800 |
| 195 pages in chapters | numbers follow | 550 | 1480 | 1560 | 2120 | – |
| | numbers wait | 530 | 690 | 710 | 880 | 150 to 2600 |

- **Without chapters the gain is partial**: an edit that adds something numbered still costs half more than a letter,
  since Typst places every page after it again, and a citation gains nothing to speak of.
- These are means of two or three turns on a machine that did other work (a load of 4 to 9), on 24 December 2026: good
  for the order of size, not for a difference of 10 %. How they are measured is in [speed](../speed.md#numbers-that-wait).

## Between a window and a session

A window is written in TypeScript, a session in Rust. They exchange messages, defined
once, in `decker-host`:

- a **call** from the window, with its **reply** (`Call`, `Reply`): open, input, save, a
  question;
- a **push** from a session (`Push`): the pages that changed, the caret.

As JSON, a call reads `{"type": "Save", "value": {"session": 1}}`.

The TypeScript types of the messages, and of everything they hold (a block, a layout,
a diagnostic), are **written from the Rust types** into `kit/apps/ui/src/wire/` by
`cargo run -p decker-host --example wire`. A test fails when they are out of date; the
TypeScript compiler then shows every place of the front end a change concerns.

`Host` answers the calls and does not know how they travel: through Tauri in an app,
through a web socket when the front end is developed in a browser, directly in tests
(`crates/decker-host/tests/host.rs`, where a whole editing session is played in JSON).

In the desktop apps the calls are sent one after the other (`ui/src/backend/ordered.ts`),
so that keys reach the session in the order typed. The cost: a call that never answers
holds every call after it. Nothing may fail in silence, then:

- a call refused (`Reply::Failed`) or that could not be made at all is said in the window
  (`refused`, in the status bar) and is in the log; so is a call that has not answered after 10 seconds;
- the calls about the diagnosis itself (`Call::Diagnosis`) go at once, outside the order: "Copy
  diagnostics" answers when nothing else does, and when the program does not answer the window says
  what it knows alone.

## Inside the session

`decker-session` is read in this order:

| File | What it holds |
|---|---|
| `folder.rs` | The files: reading, saving without ever leaving half a file |
| `folder/pictures.rs` | How a picture becomes part of the folder |
| `on_disk.rs` | Which files the text is in, and what each held |
| `saving.rs` | Which state is saved, which is kept aside |
| `recovery.rs` | The recovery copies, on this computer and not in the folder |
| `companions.rs` | The notations and bibliography files of the document |
| `history.rs` | Undo and redo |
| `view.rs` | The pages, and which of them changed |
| `whole.rs`, `typesetting.rs` | Typesetting the whole away from the thread; when |
| `check.rs` | The checks of the document |
| `count.rs`, `complete.rs` | Word counts; completion after `@` and in formulas |
| `open/mod.rs` | `OpenDocument`: all of the above put together, as plain calls: its opening, its commands, their undoing |
| `open/save.rs`, `open/outside.rs` | Saving; what someone else does to the files |
| `open/pdf.rs` | The document as a PDF |
| `open/pages.rs` | The pages of an `OpenDocument`: whole, echoed, looked at |
| `open/stretch.rs` | The few pages shown while a long document opens |
| `open/input.rs`, `input/keys.rs`, `input/mouse.rs` | The selection, and what each key and click does |
| `requests.rs` | What goes between an app and the thread: `Request`, `Event` |
| `worker.rs`, `queue.rs` | `Session`: the thread, which only carries messages to an `OpenDocument`; what it is asked, in order |
| `worker/pages.rs` | How the thread has the pages made and sends them |
| `project.rs` | A Typst project ([files](files.md#typst-projects)) |
| `slides/` | A presentation: `OpenPresentation` and `SlideSession` ([slides](stage.md#the-session-of-a-presentation)) |

The logic is in `OpenDocument` and is tested without a thread (`tests/open.rs`); the
thread is tested for what only it does (`tests/session.rs`): order, coalescing, closing.

## From a document to its pages

What `decker-typeset` does, in the order of its modules:

1. `write`: the document becomes Typst source. The source is built as a tree
   (`source`), so that escaping is done in one place and each piece remembers which text
   of the document it comes from. The source only says *what* there is:
   `#figure-block(..)`, `#theorem-block(..)`.
2. `template/decker.typ`: *how* it looks. It is plain Typst, served to the compiler as
   `/decker.typ`, and takes the resolved layout as an argument.
3. `engine`: the Typst compiler, in a closed world. What it serves comes from four
   places only: the source; the document's folder (`Files`: pictures, `.typ` files, and
   the font files of `fonts/`, read again when they change); modules made for the run
   (the notations, `definitions.typ`, the layout's template: their text is given in
   `Options`, so a mistake in them names its file and line, `Diagnostic::file`); and
   what decker carries (the fonts of `typst-assets` and those of slides, `src/bundled.rs`; the Typst packages of
   `packages/preview/`, embedded by `build.rs` and read in `src/packages.rs`). A package
   that is not carried is refused with a message, never fetched.
   One thing comes from the computer: a letter that none of decker's fonts has (Japanese, Hindi, an emoji) is
   printed with a font of the system, for this letter alone, and the person is told (`src/borrowed.rs`).
   The letters of Hindi in the font of formulas do not count: it cannot join them into words (`src/fonts.rs`). Nor do those of
   Georgian and Armenian in the font of code, all as wide: they are for code, and for a computer that has no other.
   Arabic is printed with Noto Naskh Arabic, which comes with decker (`ARABIC_FONT`).
   `definitions.typ` is imported by the source (`#import "definitions.typ": *`) and its
   module is handed to `decker.styled-block` and `decker.styled-text`, which call the
   function named like the style. When Typst refuses one of these files outside a block,
   `typeset` leaves the file out and reports it (`Typeset::file_problems`).
4. `typeset`: if Typst refuses a block, that block is set aside, shown as a red box, and
   the rest is compiled again. For two mistakes Typst gives no place: a damaged picture (each picture is
   tried alone, `damaged.rs`), and what a package such as CeTZ refuses (the source is compiled without some of the
   blocks until the mistake is gone, `blame.rs`; slides do the same). It chooses between one source and [parts](#a-long-document-by-parts).
5. `echo`: one block alone, on the pages of before ([above](#a-long-document-in-two-steps)).
6. `geometry`: the compiled pages are read back to know where each character of each
   text is: that is how the caret is drawn and how a click finds its place.
7. `output`: pages as SVG for the window, PDF for export.

## The two views of a document

A document can be edited in its pages or as its source (Markdown with Typst formulas),
side by side. There is one open document behind both:

- typing in the pages is an `Input`; the session turns it into a command;
- typing in the source sends the whole text (`Call::SetSource`) after a short pause.
  The session reads it as a document and changes the open one into it
  (`Editor::rewrite` in `decker-doc/src/edit/rewrite.rs`): the blocks are lined up, a
  block that was edited keeps its identity and takes its new content, the others are
  inserted or removed. It is one command: one step of undo, one typesetting.

After any change the pages are pushed; the source pane asks for the text again
(`Call::SourceView`) unless the keyboard is in it, so that text is never replaced under
the fingers. A source that cannot be read changes nothing and is reported. The panel can also show the Typst of the export, which is only
read: see [under the hood](labels.md#2-under-the-hood).
