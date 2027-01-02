# Files

What a document is on the disk: one file or a folder, what is in it, how it is saved without ever being half
written, and what a person can count on whatever happens to it.

## One file or a folder

A document or presentation is **one file** by default, `.dkw` (decker Write) or `.dks`
(decker Stage); a folder is still allowed everywhere a file is. Everything that takes a path
(the host's Open, Create, Import, Join and Save as; `decker typeset|export|check|import|host`;
Python `decker.open`) takes both. The code is `kit/crates/decker-container`, and the host,
the command line and Python use only it ("where the document lives").

**The file** is a zip of exactly the folder's contents, `.git` included, so versions and
sharing travel with it. The first entry is `.decker`, stored, a line like
`decker-file 1 document`: it names the kind and the format version. A higher number than decker knows is
refused as saved by a newer version. The number is the lowest that says what is in the file:

| Number | What needs it |
|---|---|
| 1 | nothing special |
| 2 | a document with [chapters in files of their own](chapters.md), which an older decker would show empty |
| 3 | a presentation painted with [the colors of its theme](themes.md#colors-by-role) |
| 4 | a presentation with a [gradient](themes.md#gradients), something [seen through](themes.md#what-is-seen-through), a numbered list or a look for the levels of its lists |

For a presentation it is that of the first line of its `presentation.toml` (`format = 3`), written only when it is
needed, so that a folder is refused in the same words. Entries are sorted and dated 1980, so the same folder
always gives the same bytes. Pictures, fonts, PDFs and git objects are stored; the rest is
deflated. Left out of the zip: recovery copies, temporary files, `.DS_Store`, git lock files,
symlinks.

**Opening** unpacks to a per-person working folder: `$DECKER_SETTINGS_FOLDER/open`, else the
local data folder (`%LOCALAPPDATA%\decker\open`, `~/Library/Application Support/decker/open`,
`$XDG_DATA_HOME/decker/open`). Each file gets `<hash of its path>/` holding `lock`,
`work.json` (what the file was when unpacked) and `<name>/`, the folder the session works on,
unchanged: the session knows nothing of zips. The working folder is outside the document, so
no pack can contain itself.

**Saving** is the session's save, then a repack: write `.<name>.<pid>.decker-tmp` beside the
file, flush it to disk, rename it over the file (retried on Windows, where a virus scanner
may hold it). A failure leaves the old file whole and the temporary file removed. Versions,
sharing (Send, Receive) and drawings also repack, so the file is never behind the working
folder after an action that changes history. The whole file is rewritten each time: at these sizes nothing
more is needed.

**Closing** a saved file removes its working folder. One with unsaved work stays, and the next opening goes on from
it. Once per run the leftovers of crashes are swept: only folders that are clean, unlocked and not in use.

**Smaller choices.** Talk and the read commands of the command line open a private read-only
copy (`Working::view`). The macro consent is asked once per
*file path* (`DECKER_FILE`); `DECKER_FOLDER` is the working folder, and a document's own
`macros/` lives in it and travels at the next save. "Open macros folder" opens the working
folder's. Save as converts file to folder and back, keeping history; the ending decides, and
the box adds `.dkw` or `.dks` when none is typed. Export boxes take the right filter and
ending, except the exports that write several files (LaTeX, Typst, Markdown), which take a
folder name. There is no encryption.

## What is promised

What a person can count on, whatever happens to the file. It holds for documents and presentations, files and
folders, unless a line says otherwise. Each line has [a test](#the-tests); a change of the code that breaks one
is a bug, not a choice. How it is done is in [the next part](#how-it-is-kept).

### One window

- On one computer, for one person, a document, a presentation or a Typst project is open in one window at a time,
  whether it is a file or a folder, and whoever opens it: an app, a script, an assistant. The second is told that it is
  open already.
- When the program that has it ends, in whatever way, it can be opened again at once. There is no lock to remove by
  hand.
- A chapter open alone has its window beside that of the whole document; the same chapter has one.
- What only reads does not ask and stops nobody: decker Talk, `decker check`, `typeset` and `export`.
- A command that changes a folder (`decker copy`, `decker notations --import`) is no window. It is refused when unsaved
  work is kept for the folder, of an open window or of an earlier run, as it is for a `.dkw`. Otherwise it changes the
  files, and a window that has them open reads them again, or asks when something was typed in the last 15 seconds.
- Nothing of this is in the folder or in the file: a synchronizer has nothing to carry, and git nothing to see.

### Save

- The window says "Saved", and a call answers `Done`, only when the work is on the disk.
- The file is the old one or the new one, never half of one. When it cannot be written (full disk, no
  right), it is as it was, the reason is said, and the work stays open and unsaved.
- The file keeps its place and its rights: a link is followed, and who may read it does not change. A
  read-only file is refused.
- What someone else wrote since the file was read or written here is never erased without asking.
- A file that is gone is made again under the name it was opened by, and the person is told.

### Save as

"Save a copy" is the same.

- The new file or folder holds the work as it is on the screen, unsaved changes included, with its versions.
- The original stays exactly as it was last saved, and does not offer that work at its next opening.
- The window goes on with the copy as if only the name had changed: what can be undone, the cursor and the place in
  the document stay. A copy that cannot be made leaves the window with the original.
- It is refused while a drawing of the document is open. Write closes the drawing first, so a person does not meet this.
- It works when the original's disk does not: it is the way out when a save fails.

### Unsaved work

- While there is unsaved work, a recovery copy of the text is written every 15 seconds, also while the person
  types without a pause. At worst, a crash or a power cut loses 15 seconds.
- What is closed before anybody answered loses nothing: a last copy is written. So it is for a script that ends, and for
  an app that the system ends without a question (**Quit** in the Dock of a Mac, a computer that shuts down), unless it
  ends it by force.
- **It stays on the computer where it was typed**: it is never offered on another computer, a synchronizer does not
  carry it, and nobody else can drop it. Only when the data folder of decker cannot be written is the copy beside the
  text, which is better than none: it then goes where the folder goes.
- At the next opening, the work is offered. Taking it back leaves it unsaved, and it is offered again until it
  is saved. Dropping it gives the document as it was saved.
- When someone else changed the file since that work started, taking the work back is not saving over their version: the
  question of [the file changed by someone else](#the-file-changed-by-someone-else) is asked, and nothing is written
  before the answer.
- What a person drops, by **Don't save** or by reading the file again, is not offered later.
- An offer nobody answered is never erased: it is made again at a later opening. The latest work is offered first.
- For a `.dkw` or `.dks` file, pictures and notations added and not saved are kept and offered too.
- A drawing has work of its own, offered when the drawing is opened. Problems of its document says so.
- Unsaved work is kept as long as its document is there, however old. When the document is gone, it is kept for **180
  days** after decker first found it gone (it looks once per run), then removed.

### The file renamed or moved outside decker

- After a crash or a closing: a `.dkw`, a `.dks` or a folder opened under its new name offers its unsaved work, as long as
  its contents are those the work started from, and nothing is left at the old place. A folder renamed on its disk
  offers it whatever its text has become.
- When another file was put in the old place, the work goes to the renamed one.
- A copy does not take the work of its original, also when a co-author changed the original since.
- While it is open: Save makes it again under the old name, and says so. decker does not guess where it went.

### The file changed by someone else

By a synchronizer, or another program.

- With nothing unsaved here, it is read again within a second, and the window says so.
- With unsaved work here, nothing is read and nothing is written. The window asks once for each version that
  arrives, and again at each save: replace their version, save a copy, read the file again (dropping what is unsaved
  here), or keep working.
- A change is seen even when it leaves the date and the size of the file as they were.
- A `.dkw` that is still arriving, and is not whole, changes nothing until it is. A presentation someone else left
  unreadable is not read, nor written over without the question.
- An undo that would write the bibliography or the notations back as they were is refused when someone else changed them
  since.
- The notes of a slide and the source are sent after a pause in the typing. While one of them holds something, the
  files are not read again: slides that come or go would give the words to another slide. A field with the cursor in it
  shows someone else's version as soon as it is read, before the next key.

### Chapters in files of their own

All the above holds for the set of files of a document, with this to add:

- A save writes the files whose text changed, and no other. When there are several, a copy of the whole is written
  first and removed last: after a crash between two files, the work is offered. Taken back, it goes on from the files
  that save had written: they are nobody else's version, and nothing is asked about them.
- Each file is the old one or the new one. The files of chapters are written before `document.md`, so the document
  never names a chapter that is not there.
- A file decker did not read is never written over: not one that is missing or that cannot be read (its chapter says so,
  and Problems too), nor another file of the folder that has the name of a new chapter.
- A chapter changed by someone else is read again alone, also when there is unsaved work in the others, and what can be
  undone in the others stays. With unsaved work in that chapter, the question names it, and reading the file again
  drops the unsaved work of that chapter only.
- The file of a chapter that is no more is removed by the save, unless someone else changed it: then it stays, and the
  person is told.
- Nothing is read or written through a link that leads out of the folder.
- A chapter open alone writes its own file and no other. The same is promised of it as of a document: its unsaved work is
  kept, offered when that chapter is opened again, and said in the Problems of the main document meanwhile.
- No word of a chapter file is lost by a save, whatever is in the file: a second chapter, no title, a comment on nothing,
  code that is never closed. What decker shows elsewhere is saved elsewhere too. Notes in a TOML header (`# …`) and
  attributes decker does not know are not kept, as in `document.md`.

### What is not promised

- That a document is open on one computer only, or by one of the persons who share a computer or a disk
  ([why](#one-window-for-a-folder)). The versions of two of them are not merged by themselves, nor those of one
  chapter: that is what [sharing](sharing.md) is for.
- Undo across a closing.
- The last 15 seconds before a crash or a power cut.
- The work of a crash on another computer. A document on a USB stick offers it at its next opening on the first one.
- The work of a crash when the document was moved to **another disk** and something else took its old place, or, for a
  folder, its text was changed: it stays with the old place. The same wherever it was moved, on a disk that gives
  its files no lasting numbers (some network shares, memory cards). It is never given to a wrong file there.
- To know a disk that is unplugged from a document that is gone. A copy opened meanwhile can be offered the unsaved work,
  and when the disk stays away for 180 days, the unsaved work of a folder on it is removed.
- To know apart two new documents with the same title and nothing else in them. If the first is removed with unsaved
  work, the second can be offered it.
- A lock in every case. A folder renamed while it is open can be opened under its new name (the unsaved work stays with
  the first window), and on a computer whose data folder cannot be written or has no locks, a folder opens without one.
  Neither does harm: each window still looks at what the other saved.

## How it is kept

### One window for a file

The lock is one of the operating system (`decker-container/src/lock.rs`), on `<hash>/lock` beside the working folder. The
system takes it back when the program ends, however it ends.

### One window for a folder

Two windows with one folder would not write over each other, since each looks at what the other saved. But the second
would be offered the unsaved work of the first as that of a crash, and "Drop" there, or a script, which drops it unasked,
would remove the only copy of it. So the text that is open is locked in the same way (`one_window.rs`), on an empty file
in the data folder, `locks/<hash>`, named by the full path of the text. The host holds it for each session (`held` in
`decker-host/src/host.rs`), and "Save as" goes from the lock of the original to that of the copy.

**Why the lock is not in the folder.** A lock file there would travel. A synchronizer brings it to the other computer some
seconds or some hours late, so two people can both have "the" lock; and after a crash, or on a computer that was closed
and taken away, it stays, and nobody can tell it from that of a colleague who is writing. A person who is told so too often
learns to remove it. The system's own lock has neither fault, but it does not leave the computer. So between two
computers the folder can be open twice, and what protects the work is that the version of someone else is
read when nothing is unsaved here, asked about when something is, and never written over.

### The recovery copies

| Of | Where | Kept by |
|---|---|---|
| a folder | `kept/<hash>/` beside `open/` in the data folder, with `kept.json`: what the text and its folder were | `decker-container/src/kept.rs` |
| a `.dkw` or `.dks` file | its working folder, which is on this computer already: `.document.md.recovery` | `note.rs` and `earlier.rs` there |

- A run never writes in a copy it did not make: the first is `document.md.recovery`, the next `document.md.2.recovery`
  (`decker-session/src/recovery.rs`).
- Beside a copy in `kept/`, `document.md.recovery.held` has a number for each file the work started from
  (`recovery/started_from.rs`). When the work is taken back, a file with another number was changed by someone else.
- The host tells the session of the place (`Session::open_keeping`); the commands that only read do not, and one that
  changes the files asks `has_unsaved_work` first.
- A file or a folder that was renamed is known by the number its disk gives it (`mark.rs`), which a rename keeps and a
  copy does not, together with the date it was made: Linux gives the number of a deleted file to the next one. For a
  folder it is the number of the folder itself, since each save makes another file of the text.
- An app that ends closes its documents first (`keep_work` in `decker/src/shell.rs`): the system may end it without
  closing its windows. How a Quit asks about each window is in `decker/src/quitting.rs`.

### Whose version is on the disk

A date is not enough: what someone else writes in the same tick of the clock has the same one, and may have the same
length. So what a file holds is compared too, by a number made from it.

- A file of a folder is told by its date, its size and that number (`decker-session/src/written.rs`). A look now and then
  reads the file only while its date is new, a save always does.
- For a `.dkw` or `.dks` file, the list at its end is what is read (`members_stamp` in
  `decker-container/src/zipped.rs`): it has the checksum of each file in it, so the pictures need not be read.
- A picture, or any other file the pages were made with, is told by its date alone. Typesetting notes each file it reads
  (`decker-typeset/src/files_read.rs`), a look compares the dates, and the pages are made again when one changed, was
  removed or has come ([in steps](small-pictures.md#a-picture-replaced-on-the-disk)).
- A window whose field holds something it did not send yet says so (`Call::FieldHolds`), and the looks wait.

### Where it is in the code

| File | What is there |
|---|---|
| `decker-session/src/saving.rs` | which state is saved, kept aside and offered, for documents and presentations alike |
| `decker-session/src/on_disk.rs` | which files the text of a document is in, what they held when read, and the order they are saved in |
| `decker-session/src/open/save.rs` | the saving of an open document, which puts the two together |
| `decker-session/src/open/outside.rs` | what is done when someone else changes the files |
| `decker-session/src/put_whole.rs` | a write that is whole or not at all |
| `decker-container/src/working.rs` | a `.dkw` or `.dks` file that is open |
| `decker-host/src/files.rs` | opening and closing one, and the locks of the sessions |
| `decker-host/src/saving.rs` | packing after a save, Save as, the question, reading the version of someone else |
| `decker-host/src/going_on.rs` | the session that goes on with its copy |

### The tests

| Test | What it tries |
|---|---|
| `decker-host/tests/promise.rs` | each line, for a document, one with chapters in files and a presentation, as a file and as a folder |
| `decker/tests/killed.rs` | the real program, killed: what is offered, and that its lock is gone |
| `decker-host/tests/one_window.rs` | the second window, whoever opens it |
| `decker-session/tests/kept.rs` | two computers with one folder; a folder renamed, moved and copied |
| `decker-container/src/kept.rs`, `mark.rs` | what is found again, what is removed and when |
| `decker-container/src/tests_faults.rs`, `decker-container/tests/promise.rs` | every write failing in turn; renames, a stop between two steps |
| `decker-session/tests/open.rs` | saving and reading again |
| `decker-session/tests/chapters.rs` | a stop after each file of a save; a chapter changed, missing, or not ours |
| `decker-session/tests/chapter_shapes.rs` | chapter files made at random |
| `decker-session/tests/alone.rs`, `decker-host/tests/chapter.rs` | a chapter alone |
| `rescue.test.mjs` of Write and Stage | the program really killed, seen from its window |

## The files of a document

A document is a folder (or, packed, a `.dkw` file of it: see above):

```text
my-paper/
  document.md      the text: a TOML header, then Markdown, one sentence per line
  chapters/        the chapters kept in files of their own, if any (see chapters.md)
  references.bib   the bibliography
  notations.toml   the notations and acronyms
  values.toml      the named values (`val.D1`)
  definitions.typ  Typst definitions: `#let`s for formulas, functions that style
                   paragraphs and characters (a function `note` is the style "note")
  fonts/           font files (.ttf, .otf) the layout and the definitions can name
  figures/         the pictures, and the drawings (folders ending in .drawing)
  .git/            its versions (hidden)
```

One sentence per line makes versions readable and lets two people change different
sentences of a paragraph without conflict.

### The history that comes with a document

A document comes from anybody, and its `.git` folder with it. Settings of git can name programs to start, other folders and other
servers, so those of a document are not obeyed. decker gives libgit2 a clean copy of them (`decker-history/src/trusted.rs`,
`decker-disk/src/gits.rs`), made at each opening, in memory, with these only:

| Setting | Used for |
|---|---|
| `core.repositoryformatversion`, `core.filemode`, `core.ignorecase`, `core.precomposeunicode`, `core.logallrefupdates` | reading the files of the folder as they were written |
| `remote.<name>.url` | the shared place |
| `branch.<name>.remote`, `branch.<name>.merge`, `user.name`, `user.email` | kept in the copy; decker does not use them |

decker sets the rest itself: `core.autocrlf` and `core.symlinks` are `false` (a link in a version comes back as a small text that says
where it led), and what is received goes to `refs/remotes/<name>/`, never over our versions. All others are ignored: `pushurl`,
`insteadOf`, `http.*`, `credential.*`, `core.worktree`, `core.sshCommand`, `core.fsmonitor`, `core.hooksPath`, `include` and
`includeIf`… The settings **of the computer** (`~/.gitconfig`) are read as git reads them: a credential helper or a proxy goes there.

- In a **folder**, the file `.git/config` is left as it is, for whoever uses git there: git itself does obey it.
- Out of a **`.dkw`**, it is written anew with the settings above, and scripts (`hooks`), `commondir`, `alternates`, other working
  folders and other spellings of `.git` are not unpacked.
- A `.git` that leads to the history of another folder is refused, unless that history names the folder back, as those of
  `git worktree` and of submodules do.

decker starts no `git` program on a document. The one it may start is the credential helper that the settings of the computer name,
when a shared place asks for a key and none was typed. It starts in a new empty folder, never in the folder decker was started from:
a helper is often `git` itself, which obeys the settings it finds around it (`decker-history/src/keeper.rs`). Where a document may be shared is in [sharing.md](sharing.md#the-address-of-the-shared-place).

## Drawings in a document

A drawing is a figure whose picture is a presentation of one slide, drawn with the
canvas of Stage.

- **Storage.** A drawing is a folder whose name ends in `.drawing`, such as
  `figures/drawing-1.drawing/`. It holds `presentation.toml`: one slide, no theme, the
  slide the size of the drawing (360 × 216 points at first, no side under 24). The
  figure names the folder as it would a picture: `![A pump](../figures/pump.drawing)`.
  The pictures put in the drawing are kept in its folder. `decker_doc::is_drawing`
  tells a drawing from a picture; `decker_slides::new_drawing` makes the presentation.
- **On the pages.** Before a document is compiled, `decker_typeset::drawing::prepare`
  typesets each drawing as a presentation, in the text fonts of the document, and puts
  its page as SVG among the files under `{source}.svg`. The writer names that file in
  the figure, so the drawing is vector on the page. The SVGs are kept in the `Engine`
  by a hash of the drawing's text, folder and fonts (64 at most). A drawing that cannot
  be read or typeset sets its figure aside, as a picture that is missing does; an
  element Typst refuses gives a `typeset.drawing` warning placed at the figure.
- **Exports.** A Typst project copies the SVG with the other files used. LaTeX and
  pandoc get a PDF of the drawing (`{source}.pdf`), Word a PNG
  (`decker-convert/src/drawings.rs`). A drawing that cannot be made into a picture
  gives `latex.drawing`, `pandoc.drawing` or `word.drawing`.
- **Session and host.** `Call::AddDrawing` makes a new drawing folder in the document
  and answers its path (`decker_session::create_drawing`); Write then puts the figure.
  `Call::OpenDrawing` opens the drawing in a presentation session of its own, as Stage
  opens a presentation (`Reply::Opened`). `Call::Refresh` asks the document to typeset
  again, since a drawing's file changed under it.
- **Undo and save.** While a drawing is open, undo and redo are the drawing's alone;
  the document's undo does not reach into it. The drawing is saved to its file on Done
  and on each Mod+S, whether the document is saved or not, and the pages are typeset
  again after each save. Undoing the insertion of a drawing removes the figure but
  leaves its folder, as a picture taken into the folder stays.
- **In Write.** Insert > Drawing makes one and opens it. A double click on the figure,
  the inspector's "Edit the drawing", or Insert > Edit the drawing (with the figure or
  its caption selected) opens it. `Drawing.svelte` then takes the place of the pages:
  a bar with the insert tools and Done, the `Canvas` with the drawing as its
  `SlideSource`, and `DrawingPanel.svelte` (the `ElementPanel` of the element
  selected, or the width and height of the drawing). Its commands are in
  `write/src/drawingCommands.ts`; Done (or Mod+Enter) saves, closes and goes back to
  the text.

## Typst projects

A path that ends in `.typ` opens a *project*: Typst source with no decker document
behind it. It has a session of its own kind (`decker-session/src/project.rs`), much
smaller, that sends the same events; the host keeps projects beside the documents
(`decker-host/src/project.rs`) and answers the few calls that mean something for
them (source, save, pages, PDF). The window shows the source editor beside pages
that are only looked at.
