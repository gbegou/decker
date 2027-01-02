# The apps and their windows

How the apps are made on the side of the window: the folders of the front end, windows that share one
document, and the two managers.

## The front end

Under `kit/apps/`, one npm workspace:

- `ui/`: what the four apps share, in Svelte and TypeScript.
- `write/`: **decker Write**, for documents.
- `stage/`: **decker Stage**, for slides.
- `talk/`: **decker Talk**, for presenting.
- `library/`: **decker Library**, for the bibliography, the notations and the pictures of a person.

The four are one program, `kit/crates/decker`, with the command line:

| In `kit/crates/decker/src` | What it does |
|---|---|
| `lib.rs`, `main.rs` | Asks `decker-mode` which app or command is wanted, and starts it |
| `identity.rs` | What makes the system see four apps: the name, the icon, the folder of the web view's data; where the page of each is |
| `shell.rs`, `failure.rs` | What is the same for all: the log, how a window is made, the end, a failure of the thread that draws |
| `apps/write.rs`, `stage.rs`, `talk.rs`, `library.rs` | What the windows of each may ask. Talk's lists the screens, opens and places the windows, and can send its calls to decker Stage's host through a pipe |
| `handed.rs` | The files a Mac hands to an app that runs: the page opens one in its free window, or starts the app once more |
| `quitting.rs` | Quitting: each window with unsaved work asks first. The menu of a Mac has a Quit of our own, since the usual one ends the app unheard |
| `unanswered.rs` | A window with unsaved work whose page is dead or stuck: three seconds after its close button, a box of the system offers to close it. The unsaved work is kept and offered at the next opening |
| `dropped.rs` | On Linux, the files dropped on a window of Write or Stage: the web view hides them from the page, so Tauri takes the drop and the page asks for each file (`ui/src/backend/dropped.ts`) |
| `apps/documents.rs` | What Write and Stage have alike: opening another app, and the commands both register |
| `apps/panels.rs`, `present.rs` | The windows of the managers; starting decker Talk |

Each app started is a process of its own. The Rust side passes messages between the windows and the sessions; it holds no
document logic. How an app is installed on each system: [the installer](../installer.md#one-program). The front end of an
app (`write/src/`, `stage/src/`) says which parts of `ui/` it shows and which commands it has; the build puts the four in
`kit/apps/dist/<app>`, inside the program. Each also runs in a plain browser against `decker serve`
(`?serve=port&open=path` in the address), which is how its tests in `e2e/` drive it.

Inside `ui/src/`:

| Folder | What it holds |
|---|---|
| `wire/` | The TypeScript types of the messages, written from the Rust types. Never edited by hand |
| `backend/` | `Backend`: how a window makes calls and hears pushes, asks for files, reads and writes the clipboard. One form for a browser (`socket.ts`); the Tauri form is in each app |
| `diagnosis/` | What the window writes in the log and shows when something is wrong: `lines.ts` (the lines), `calls.ts`, `input.ts` (the keys), `shape.ts` (a message without its text), `page.ts` (what the window says of itself), `diagnosis.svelte.ts` (the commands and their state) |
| `session/` | `OpenFile`: what an open document and an open presentation share (is it saved, did it change outside, undo, saving, exports); `fileWork.svelte.ts`: what a window does with other files (a copy, an export), which `parts/FileNews.svelte` tells |
| `document/` | `OpenDocument`: the window's end of a session (it sends inputs, keeps pages and caret). `keys.ts`: which key means what. Small helpers for tables, reviewing, plain texts; `fields.ts`: panels described as lists of fields; `folds.ts`: which groups of a panel are open |
| `slides/` | `OpenPresentation`, the twin of `OpenDocument` for a presentation (slides, their pages, the slide shown with its selection and frames, the model). The canvas's logic, with no window: `geometry.ts` (hits, handles, resizing a turned box), `snap.ts`, `drag.svelte.ts` (a drag, from the press to the command), `keys.ts`, `selection.ts`, `typing.ts` (typing on the slide: which elements, where the caret starts, the keys, double clicks), `text.ts` (the notes in a plain field), `sorter.ts`, `present.ts` (the clicks, the moments of a talk, the keys of a speaker, transitions, videos), `fields.ts` (the inspector's fields). `source.ts`: `SlideSource`, all the canvas needs. For decker Talk: `talk.svelte.ts` (the presenter's state), `follow.svelte.ts` (the audience's end of a session), `timer.ts`, `notes.ts` (notes to read) |
| `find/` | The state of the Find bar, for a document and for slides |
| `library/` | A library open by itself: what decker Library and the managers of Write share (the list, its filters, the summaries) |
| `icons/` | The icons, drawn for decker, and which command has which |
| `tooltip/` | The hint shown under the mouse |
| `commands/` | The registry of commands: each command once, with its shortcut. Toolbars and shortcuts read it. `keyNames.ts`: the keys that the web view of Linux misnames (Shift+Tab), put right before anything hears them; each `main.ts` calls it first |
| `words/` | Every word the person reads, one file for each part of the apps; each text says what it is ([the rules](../wording.md)) |
| `parts/` | The components: pages, source editor, menu bar, toolbar, paragraph style, outline, panel of what is selected (`Inspector`), panel of the document (`DocumentPanel`), changes and comments (`Review`), find and replace (`FindBar`), problems, command palette, settings, status bar. `parts/slides/`: the canvas, the sorter, the notes, the inspector of slides and elements, present mode; for Talk the screen of a moment (`Screen`), the presenter's view (`Presenter`), the strip of slides, the notes to read |
| `panels/` | Which panels have a window of their own (the managers of entries and notations), and where they are now |
| `spelling/` | What a window knows of spelling that is the same for a document and slides: the switch, the calls about one word |
| `macros/` | The list of macros, the one that runs, what it printed; the commands of the Macros menu |
| `assistants/` | The assistants that work on what is open: the line under the menus, its questions |
| `talk/` | decker Talk without its windows: what is presented (`deck.ts`: a presentation or a PDF), the ink, the keys, the rehearsal, the screens |
| `settings/` | What the app remembers from one run to the next: the name of the person, the documents opened lately |
| `theme.css` | Every color and size, as named variables |

The front end decides nothing about the document. A key press is sent as it is; the
session answers with pages and a caret; the components draw them. Logic that needs no
window is in plain `.ts` files with unit tests beside them (`keys.test.ts`).

**The panel of properties** (the inspector) opens by itself for a formula, a citation or a
block selected as a whole. For the other things that have properties (the table a cell is
in, a heading, a list item, a theorem) it does not open at each move of the caret, which
would take room from the page; the status bar shows a small button naming the thing
("Heading properties", `document/properties.ts`) while the panel is closed. F4 opens the
panel with the keyboard in its first field, or takes the keyboard to it, and gives the
keyboard back to the page when pressed in it; once open the panel follows the caret.

**What is typed after a shortcut goes where the shortcut leads.** A command waits until the window knows what the
keys before it did, which takes a moment on a slow machine. Every key pressed meanwhile is held: letters, Enter, Tab,
Escape, the arrows, other shortcuts. Once the command is done, the keys are pressed again one after the other, on what has the keyboard by
then: the box or the field that opened, or the text after a command such as Bold. When a box cannot open (a link with
nothing selected), its keys are dropped; none goes in the text behind. One place does this for both apps, `InOrder`
in `document/order.ts`, with the browser's part in `commands/keyboard.ts`. A command has nothing to do for it, except
one that opens a box or a field, which says `opens: true` so that the keys wait until it shows. A test fails when a
command with a shortcut acts on its window and neither says it nor is in the list of those looked at (`commands/opens.test.ts`), and
`e2e/late_boxes.test.mjs` of both apps presses the keys at once on a slow machine, after every shortcut there is.

- A key that goes to a panel, or stays in the text (F4, F6), says `opens: "perhaps"`: its keys are never dropped.
- A command that knows only later whether it opens something gives a promise of it to `order.until`: whether Ctrl+W asks about
  unsaved changes (`Leaving`, for every way of leaving a file), whether F7 finds a word. When it gives `false`, the file closes and
  the keys are dropped; with `"perhaps"` they go where the keyboard is.
- A command that asks the session something before it puts anything in gives its promise to `order.until`, and sends the rest through
  `order.part` (`insertIndexEntry` in Write), or what it sends would wait for itself.
- Letters made by an input method or a dead key are not held; they wait their turn like the rest, in the text or in the field that opened.
- When the person clicks in a field meanwhile, the keys pressed before the click go where they were pressed.

**The fields of the panels lose nothing typed in them.** What is typed is sent when the person leaves the
field, as one step to undo. Until then the field keeps it: an answer of the session that arrives meanwhile does
not write over it, and saving, undoing and the other actions that read the document send it first (`Unsent`,
`document/unsent.ts`). This is an attachment put on the ordinary field, `document/kept.svelte.ts`, in place of
`value` and `onchange`: `<input {@attach kept(() => picture.alt, (typed) => ...)} />`. A new field of a panel
takes it. A panel that sends an object whole changes the copy it sent last, not the one the session said last, or
the second of two quick changes undoes the first (`Reveal.svelte`, `Builds.svelte`, `AtomPanel.svelte`).
`e2e/fields.test.mjs` of both apps types in each kind of field on a slow machine, and saves from inside it.

## Windows on one session

A document is shown in more than one window: the pages in the main window, and each manager
(Notations, Bibliography) in a window of its own by default, or docked beside the pages as
a side panel. All of them are windows on the **same session of the same host**; nothing but
the session is shared.

**Attaching.** The main window opens the session (`Call::Open`) and names it to the others
in their address: `?panel=notations&session=3` (`ui/src/panels/panels.ts`: `panelAddress`,
`panelRequestOf`). A second window sends `Call::Follow { session }` (the same call decker
Talk's audience window uses) and is answered by `Reply::Followed`:
what the session holds (`OpenedKind`), its folder (for the title) and, for a presentation, the
moment shown. On the front end `OpenDocument.follow` does it: the follower is an
`OpenDocument` that does not own the session (`close()` only stops listening, and it keeps no
pages). In the app, Tauri gives every push to every window, so following only asks; behind
`decker serve` a page hears the pushes of the sessions it opened *or follows*
(`decker-host/src/frame.rs`, `Heard`), so `Follow` is also how a second page starts to hear.

**What a window asks of another.** Calls that change the document (a citation put at the
caret, a notation added) go to the session like any other: the session's own selection is
the caret, so "Insert at the caret" needs no window. What is not an edit goes as
`Call::Tell { session, request }` with a `WindowRequest` (`decker-session/src/window.rs`):
`Reveal` (scroll to the selection, come forward, take the keyboard: after Cite, Insert,
"go to this use"), `Dock { panel }`, `New { panel }` (open the form of a new entry in a
window that is open). A document's session says the request *after* the edits sent before it
and after typesetting them (`Request::Say`), so Reveal never overtakes the selection moving;
the host pushes it as `Event::Window`. Every window hears it and the one it concerns answers
(`Editor.svelte` answers Reveal and Dock, `PanelWindow.svelte` answers New). When a session
is closed the host also pushes `Event::Closed`, so a window that only follows it closes
itself: closing the document, or the main window, closes its managers.

**Where a panel is.** `ui/src/panels/panels.ts` holds `DETACHABLE`, the panels that can
have a window (name, title, first size); `registry.ts` gives the component of each for a file, the same
one docked and in its window (`ManagerFrame.svelte` puts the list on the left and the form on
the right from 640 px of width, and stacks them at side-panel width: a container query, one
component). `Panels` (`panels.svelte.ts`, one for each document window) answers the commands:
View > Notations opens the window, or brings it forward, where the person keeps the panel in a
window (the default), and shows or hides the docked panel where they docked it. The choice
and each window's size and place are kept per person in the storage of the web view
(`decker.panels`, `decker.panelFrames`), which all windows of an app share.
**To make another panel detachable** (Outline, Review, a macros output): add its line to
`DETACHABLE`, its component to `componentOf` (it takes `PanelProps`), and let the
Editor's command call `panels.show(id)`; no call, message, window or permission changes.

**In the app.** `kit/crates/decker/src/apps/panels.rs` makes, finds and closes the windows
(`open_panel`, `close_panel`, `close_panels_of`, `close_self`, `raise_self`), named
`panel-<panel>-<session>`; the permissions of `write.json` cover `panel-*`, those of decker Stage too; when
the main window is destroyed so are they. `ui/src/panels/tauri.ts` is the front end's
side, and keeps the size and place of the window it runs in (Tauri's move and resize
events). Nothing needs a shell at build time.
**In a browser** the window is a second page (`window.open` with the size as features,
`BrowserPanelWindows`); the tests drive it (`write/e2e/managers.test.mjs`, the other
Write tests start with the managers docked, `harness.mjs`). decker Stage has the
manager of the notations: a presentation answers the same calls as a document, and what the panel needs of
either is in `SharedFile` (`ui/src/session/shared.svelte.ts`). It has none for the bibliography:
**Insert, Bibliography library** opens the library in [decker Library](managers.md).

## The bibliography manager

A person's `.bib` file is precious, so it is never rewritten whole. `decker-science`
(`bib/source.rs`) reads it as **pieces of text**: each entry as written, and the text
between entries (comments, `@string`, `@preamble`, blank lines) as written. An edit
replaces the pieces it concerns and nothing else; the text of the fields of a changed
entry that did not change is reused, and a new entry copies the line ending, the
indentation and the quotes or braces of the file. `bib/import.rs` adds the entries of
BibTeX or CSL-JSON text and reports those already there (same DOI, same title, same key).

The session changes entries with `OpenDocument::change_bibliography`
(`decker-session/src/open/bibliography.rs`): the file is written at once (atomically, by
`Folder::write_beside`), and the step of undo remembers what the file held before and
after (`FileEdit` in `history.rs`), so undo and redo write it back. A change that also
concerns the text is part of the same step: renaming a key runs
`Command::RenameCitations` (every citation of it, notes included), and a first work in a
document that names no bibliography makes `references.bib` and names it in the title
block. `bib_entries()` (`bib_entries.rs`) is the question the window asks: each entry with its fields,
what it lacks for its type, and where it is cited (`Document::citation_uses`).

**Keywords.** `bib/keywords.rs` reads the `keywords` field (commas or semicolons, braces
protect a comma), folds a keyword for matching (`fold`: case and accents) and for
near-duplicates (`normal_form`: also hyphen/space and a plural `s`), counts them, and renames,
merges (a rename to a keyword that exists) or deletes one over a whole `BibSource`. Only
the entries that have the keyword go through `BibSource::put`, so the others are not rewritten,
and an entry keeps its own separator (one with fewer than two keywords takes the file's).

**The library.** The same mechanism serves the bibliography and the notations
(`decker-session/src/library_file.rs`: `LibraryFile<T>`, `LibraryKind`, `Presence`). The person names each library
file in `settings.toml` of the settings folder (`bibliography_library`, `notations_library`, `pictures_library`),
the file is read once and again on Reload, a write is atomic and rewrites only what changed,
and an entry of the document is compared with its twin of the file (`Presence`: in the
document, differs). In the panels `parts/library/` holds the shared parts: the source switch
"This document / Library", the bar (choose, reload) and the clash notice. The rest of this
paragraph is about the bibliography; the notations follow below. The person's `.bib` is named in `settings.toml` of the settings folder
(`decker_spell::settings_folder`, or `DECKER_SETTINGS_FOLDER`); `decker-session/src/settings.rs` reads and
writes it keeping unknown keys. `decker-session/src/library.rs` (`Library`) parses the file once into a
`BibSource`; the panel gets `LibraryView`, summaries and not entries (key, authors, year, title,
keywords, whether the document has the key, whether that work differs). The file is read when
the panel opens and on Reload, never watched. A change of the library (`LibraryChange`: rename
or delete a keyword, set the keywords of one entry, send entries of the document, choose the
file) reads the file again, changes the entries concerned, and writes it beside itself and
renames it: one atomic write, outside every document's undo. Copying from the library into
the document is a `BibChange` (`FromLibrary`, `RemoveUncited`, `RenameKeyword`,
`DeleteKeyword`; `open/apply.rs`): the entry travels as its own text
(`BibSource::entry_text`, `put_text`), the same key with the same content is left, with other
content it is a clash that is reported and left unless the library's is taken, and the citation
of what was copied is put at the caret in the same step of undo.

The host has four calls for this, `BibEntries`, `ChangeBibEntries`, `Library` and `ChangeLibrary`
(`decker-host/src/bibliography.rs`).
The panel is `apps/ui/src/parts/bibliography/`; its logic (search, sort, keys, forms by
entry type) is in `bibEntries.ts` and the typing-time logic of keywords (suggestions, filter) in
`keywords.ts`, with tests; the components only draw it. A long list is drawn in pages of
100 rows. Hayagriva `.yml`
files are listed by key for completion but not edited. A library by itself, in the windows
of decker Library, and fetching an entry by its DOI are on [a page of their own](managers.md). The panel is a manager
window of its own by default (see "Windows on one session").

## The notation manager

Like a `.bib` file, `notations.toml` is kept by hand and is not rewritten whole.
`decker-science` (`notations/source.rs`, `NotationSource`) holds the text. A change is made
on the **set** first (`NotationSet::put`, `remove`, `put_group`…), so that every rule of the
set is checked; then only the sections of the entries that changed are written again
(`write.rs` gives each section as text), in the place they were, and a section that went is
cut with the comments above it. Comments, blank lines, the order and a key the program does
not know in a section left alone stay as they were; a renamed entry keeps its place and the
`@{name}` references of the other entries are changed in the text. If the edited text does
not read back as the set asked for, the whole file is written (never a wrong file).
Moving an entry moves its text with its comments.

The session changes notations with `OpenDocument::change_notations`
(`decker-session/src/open/notations.rs`), the same way as entries: the file is written at
once, the step of undo remembers the file before and after (`after_step` reads the notations
again), and a rename also runs `Command::RenameNotation` in the same step. That command
(`decker-doc/src/edit/notations.rs`) writes the new name in every displayed formula, every
formula in a line (notes and table cells too) and every acronym of that key. Where a name is
used is found by `formula_words` (`decker-science/src/notations/uses.rs`: a word that stands
alone, not in a string, not the field of another word) and `Document::notation_uses`.
`notations()` (`decker-session/src/notations.rs`) is the question the window asks: each
entry as a flat row of text fields in the default language (the other languages are kept as
they are), its uses, the entries never used, the acronyms used and not defined. Formulas
that use a word no notation has are left to the typesetter's own "unknown variable".

Importing a LaTeX preamble is two calls. `ReadPreamble` reads the macros with the
importer's own reader (`decker-convert/src/from_latex/macros.rs`: `\newcommand`, `\def`,
`\DeclareMathOperator`, and `\newacronym`), converts each body as a formula with its
arguments kept as `#1`, and answers a review: new, same as an entry, conflicts with an entry,
or cannot be converted, with the reason. Nothing is changed. `ChangeNotations` with `Import`
then adds the chosen ones (a conflict replaces the old entry only if chosen) as one step of
undo. A symbol typed in one spelling only (Typst or LaTeX) gets the other by conversion in
the host (`decker-host/src/notations.rs`), except with arguments, where both are asked for.

**Per language.** `symbol` and `units` are written like the description: one text for every
language (stored under the file's default, the first of `languages`) or a table by language,
each value a text or a `{typst, latex}` table; `typst` and `latex` cannot be language codes.
Any text falls back to the default language alone, so a symbol, units and a description
are each free to be written for some languages only; the symbol is required in the default.
**The language of the place of use decides** (`decker-science/src/notations/placed.rs`):
a formula or an acronym takes the language of its passage (an atom has no style, so
`Text::languages` gives it the language of the runs around it when they agree), else of its
block or text box, else of the document; `NotationSet::language_at` matches that tag to the
file's languages (`fr-CA` takes `fr`), else the document's, else the default. Each output
does it its own way:

| Output | How |
|---|---|
| Typst (documents, slides, Typst projects) | a symbol or acronym form that differs is `notation-in-language(default, ("fr": …))` in `notations.typ`, which reads `text.lang` and `text.region` where it is printed; a formula or acronym inside a passage is wrapped in that passage's `text(lang:)`. One definition per notation, not one per language; a symbol the same everywhere stays `$u$`. The template's `acronym` picks the forms the same way (`AcronymForms`) |
| LaTeX | `\iflanguage{french}{β}{α}` in `notations.tex`, for the languages babel loads; a formula or acronym in a passage goes in `\foreignlanguage` |
| Word, PowerPoint | a table of symbols per language met (`docx/formula.rs`, `Symbols`); a PowerPoint text box's own language counts, and is now written on its runs |
| pandoc Markdown | the commands at the top are the document's; in another language the notations that differ are written out (`notation_latex.rs`, with the LaTeX reader's macro expansion) |
| HTML of the clipboard | every notation and style written out in the language of its place, acronyms as words (`html::Context`) |

The lists (nomenclature, acronyms) stay in the document's language. `set_languages` moves a
single text to a new default and refuses a change that leaves a needed text in none.

**The notations library.** `decker-science/src/notations/transfer.rs` copies entries between
two files (`NotationSource::adopt`) with what they depend on (`@{}` references, the style,
the groups with their parents), keeps the text as written when nothing had to change, and
adapts single texts to the target's languages; a clash with other content is reported or
resolved (`Clash::Keep` / `Take`). `decker-session/src/notation_library.rs` gives the panel
summaries only (name, kind, symbol, tags, in the document, differs); `open/notations.rs`
makes `FromLibrary`, `UpdateFromLibrary`, `AddMissing` and `KeepUsed` as one step of undo;
`Send` writes the library file outside the undo. The host calls are `NotationLibrary`,
`ChangeNotationLibrary` and the shared `ChooseLibrary` (`decker-host/src/library.rs`).
A release-only test holds 2,000 notations to a budget (`tests/library_budget.rs`).

The host has three calls, `Notations`, `ChangeNotations` and `ReadPreamble`. The panel is
`apps/ui/src/parts/notations/` (View > Notations, Insert > New notation; a window of its own
by default, see "Windows on one session"); its logic is in
`notations.ts` with tests. A presentation has the same manager
(`slides/notations.rs` answers it).

## What a window may load

A window runs the scripts that come with decker and no other, shows pictures that are in the page already (`data:`, `blob:`), and talks to the
program behind it, never to the network. The web view holds it to this: `security.csp` in `crates/decker/tauri.conf.json`, to which Talk adds the
files of the presentation, for its videos (`identity.rs`). Styles may be written on an element, since Svelte places things that way; that is
why Tauri is told to leave `style-src` as it is.

When you add something the policy does not allow, a font from elsewhere or a worker, it is missing from the window and nothing else is said on the
screen. You find out in four ways:

- the browser tests serve the pages with the same policy (`apps/policy.mjs` reads it from `tauri.conf.json`), and a file of tests fails when one of its
  pages was refused something;
- the smoke tests fail when the log of the real window says so;
- [a trial](../trials.md) has it in its record;
- the log has the line `refused by the policy of the page`, with what was refused.

`npm run dev` has no policy, because Vite puts scripts of its own in the page: run the browser tests before you believe what you see there.
Each app also has `e2e/policy.test.mjs`, which tries what a hostile document would.
