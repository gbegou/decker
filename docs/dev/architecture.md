# Architecture

A tour of the Kit: what each part holds, which part may use which, and how an edit travels
from a key press to the page. The reasons for these choices are in the design
(`docs/design/design.md`); this page is the map.

## The idea in five sentences

1. **The libraries hold the truth.** A document is a value in memory, in Rust; the windows
   only show it and send requests.
2. **Every change is an operation.** An operation is a small piece of data ("insert this
   text there"); applying it gives back the operation that undoes it. Undo, tracked changes,
   comparing two versions and merging someone's revision are all built on that.
3. **Each thing is worked out once.** The layout is resolved once and every output prints
   it; numbering is computed by one walker; LaTeX is read by one reader.
4. **Nothing blocks the window.** Each open file lives on its own thread (a *session*);
   the window sends it messages and receives what changed.
5. **The user is not bound to decker.** The file is Markdown and TOML that a person can
   read, and everything can be exported to Typst, LaTeX, Word and PDF.

## The crates

A crate is a Rust library or program: one folder under `kit/crates/` with a `Cargo.toml`
and a `src/`. They are listed from the bottom up; **a crate may use only crates above it in
this table**, never below. This is enforced by Cargo: a dependency that is not written in a
crate's `Cargo.toml` cannot be used.

| Crate | Holds | Uses |
|---|---|---|
| `decker-text` | Rich text: inline elements, styles, revisions | nothing |
| `decker-science` | Notations, acronyms, bibliography, citation styles | text |
| `decker-layout` | Layouts and their resolution, journals | text |
| `decker-spell` | Spell checking: Hunspell dictionaries, word splitting, skip rules, the word lists | nothing |
| `decker-doc` | The document: blocks, operations, commands, comments, comparison, `document.md` | text, science, layout |
| `decker-slides` | The presentation: slides, elements, themes | text, science, layout |
| `decker-typeset` | Typst: pages, caret geometry, PDF | all of the above |
| `decker-tex` | Reading LaTeX: tokens, macros, tree, math | text |
| `decker-convert` | Imports and exports | all of the above |
| `decker-container` | A document or presentation as one zip file, with its working folder, lock and atomic save | nothing |
| `decker-history` | Versions with git | doc |
| `decker-session` | An open file on its thread | all but convert and tex |
| `decker-host` | The open sessions of an app; the messages a window exchanges with them | session |
| `decker-mcp` | The tools of `decker mcp`, for assistants | host |
| `decker-shell` | What the three apps share around their windows (Tauri): start, failure, inspector, end | host |
| `decker-cli` | The `decker` command | the libraries it needs |
| `decker-corpus` | Reads the test cases kept as files | nothing; used by tests only |

What the direction buys: the document model can be read and tested without knowing Typst;
the typesetter can be replaced without touching the model; the session can be tested
without a window.

## The apps

Under `kit/apps/`, one npm workspace:

- `ui/`: what the three apps share, in Svelte and TypeScript.
- `write/`: **decker Write**, for documents.
- `stage/`: **decker Stage**, for slides.
- `talk/`: **decker Talk**, for presenting.

An app is a thin Tauri program: its Rust side (`write/src-tauri/src/lib.rs`, one
command; `stage/src-tauri/src/lib.rs` is the same; `talk/src-tauri/src/lib.rs` adds the
commands that list the screens and open and place the windows, and can send its calls to
decker Stage's host through a pipe) passes messages between the window
and sessions; it holds no document logic. Its front end (`write/src/`, `stage/src/`)
says which parts of `ui/` it shows and which commands it has. Each also runs in a
plain browser against `decker serve` (`?serve=port&open=path` in the address), which is
how its tests in `e2e/` drive it.

Inside `ui/src/`:

| Folder | What it holds |
|---|---|
| `wire/` | The TypeScript types of the messages, written from the Rust types. Never edited by hand |
| `backend/` | `Backend`: how a window makes calls and hears pushes, asks for files, reads and writes the clipboard. One form for a browser (`socket.ts`); the Tauri form is in each app |
| `diagnosis/` | What the window writes in the log and shows when something is wrong: `lines.ts` (the lines), `calls.ts`, `input.ts` (the keys), `shape.ts` (a message without its text), `page.ts` (what the window says of itself), `diagnosis.svelte.ts` (the commands and their state) |
| `document/` | `OpenDocument`: the window's end of a session (it sends inputs, keeps pages and caret). `keys.ts`: which key means what. Small helpers for tables, reviewing, plain texts; `fields.ts`: panels described as lists of fields |
| `slides/` | `OpenPresentation`, the twin of `OpenDocument` for a presentation (slides, their pages, the slide shown with its selection and frames, the model). The canvas's logic, with no window: `geometry.ts` (hits, handles, resizing a turned box), `snap.ts`, `keys.ts`, `selection.ts`, `typing.ts` (typing on the slide: which elements, where the caret starts, the keys, double clicks), `text.ts` (the notes in a plain field), `sorter.ts`, `present.ts` (the clicks, the moments of a talk, the keys of a speaker, transitions, videos), `fields.ts` (the inspector's fields). `source.ts`: `SlideSource`, all the canvas needs. For decker Talk: `talk.svelte.ts` (the presenter's state), `follow.svelte.ts` (the audience's end of a session), `timer.ts`, `notes.ts` (notes to read) |
| `commands/` | The registry of commands: each command once, with its shortcut. Toolbars and shortcuts read it |
| `words/` | Every word the person reads, in one table per language |
| `parts/` | The components: pages, source editor, menu bar, toolbar, paragraph style, outline, panel of what is selected (`Inspector`), panel of the document (`DocumentPanel`), changes and comments (`Review`), find and replace (`FindBar`), remarks, command palette, settings, status bar. `parts/slides/`: the canvas, the sorter, the notes, the inspector of slides and elements, present mode; for Talk the screen of a moment (`Screen`), the presenter's view (`Presenter`), the strip of slides, the notes to read |
| `settings/` | What the app remembers from one run to the next: the name of the person, the documents opened lately |
| `theme.css` | Every colour and size, as named variables |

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

### decker Stage and the canvas

decker Stage (`kit/apps/stage/`) has a start screen (new, open, recent, import of a
.pptx) and the window of a presentation: the sorter on the left (a right click on a thumbnail, or its "⋯" button, opens the
slide's menu, `SlideMenu.svelte`: duplicate, draft, delete, new slide, its visibility,
and a new slide after it with each layout), the canvas with the
notes under it, the inspector and the remarks on the right, the source of
`presentation.toml` beside the canvas when asked. Its commands are in
`stage/src/commands.ts`, its menus in `stage/src/Editor.svelte`, as in Write.

The canvas (`parts/slides/Canvas.svelte`) shows the page of the slide as a picture and
draws over it, in an SVG in slide points (`Overlay.svelte`), what the frames of the
session say: an invisible box a top-level element to hit, the selection with its eight
handles and its knob to turn, the ghosts of a drag and the guides it snaps to. It knows
nothing of the app: it takes a `SlideSource` (`slides/source.ts`), which
`OpenPresentation` is, both for Stage and for a drawing in Write (see "Drawings in a
document" below).

A drag is drawn as ghosts until the session answers: on release one command goes
(`Place`, `Rotate`); arrows send `Nudge`. A drag that starts beside every element
is a rubber band: on release the elements whose box it touches are selected (Shift
adds them; `touchedBy` in `geometry.ts`, `afterBand` in `selection.ts`).

A picture dropped on the canvas, or pasted when the clipboard holds a picture and no
text, has no file decker can name (a browser never says where a dropped file is; a
pasted picture has none). Its bytes go to the session in base64 (`AddPictureData`),
which writes them into the folder's `figures/` (`Folder::take_in_bytes`: only the last
part of the name is used, and only the endings of pictures are taken), and the picture
is placed at its proportions where it was dropped (`slides/pictures.ts`). This is the
same in the app and in a browser: Stage's window turns off Tauri's own handling of
dropped files (`dragDropEnabled: false`) so that the page receives them, and its
backend reads a pasted picture through the clipboard plugin. A `SlideSource` without
`addPictureData` takes no dropped pictures.

**Inserting and arranging.** Stage's Insert menu (`stage/src/insertCommands.ts`) has a
command for every kind of element, each sent as `InsertElement` with a `NewElement`;
what the element holds and where it goes is decided once, in
`decker-slides/src/edit/insert.rs`, so a script inserts the same. The kinds are those of
`ElementKind`: text box, picture, video (or animated GIF), shape, table, displayed
formula, Typst element, plan, **references** (the list of the works cited, printed
where the element is: the first one of the presentation takes Typst's one
`bibliography`, title left out; `slides.references` in the template), and group.
Ready-made outlines (triangle, diamond, pentagon, hexagon, star, callout, block arrow)
are `NewElement::Polygon`: a closed `ShapeKind::Path` from `Polygon::path`, edited as any
path. The Typst element starts from a short working example (`ui/src/slides/starters.ts`:
a CeTZ drawing, a cetz-plot plot, a listing of code), and its panel shows the markup in a
box of code (the field kind `code`). Slides made for a purpose (`AddPresetSlide` with a
`NewSlide`: a plan, a section, the references; `edit/preset.rs`) are ordinary slides of
a layout whose title says their purpose and whose body is the plan or the references.
The slide number, the date and a footer (`AddField`, `edit/fields.rs`) are text boxes
of the slide's **layout** holding `{{slide}} / {{slides}}`, `{{date}}`,
`{{presentation}}`: variables are filled in the texts of layouts and themes only (a
slide's own texts are printed as typed, so that the places of their letters stay those
of the model), hence a field goes to the layout, as PowerPoint's header and footer go to
the master. While a layout is edited, its panel lists the variables (`Variables.svelte`);
a click puts one on it. Variables can be joined: `{{section, " | ", subsection}}`
(`variables.rs`).

The Arrange menu (`stage/src/arrangeCommands.ts`) orders (front, forward, backward,
back), groups, aligns and spreads either by the selection or, with "Align to the slide",
by the slide (`AlignToSlide`, `DistributeOnSlide`), turns by quarters, mirrors, gives the
look of one element to others (`PasteStyle`, `edit/painter.rs`: fill, outline, text
alignment, size and font, a formula's size and colour), locks and hides
(`ElementAttrs::locked`, `hidden`; a locked element is skipped by every command that
moves or turns, so neither a drag nor a nudge nor an align moves it, only its panel; a
hidden one is left out of the pages and of the frames). "Repeat" (Mod+Y) runs the last
insert or arrangement again. The inspector lists the slide's elements front to back
(`Layers.svelte`) with ↑ ↓, lock and hide. The View menu turns snapping off and shows a
grid of 20-point squares that drags snap to (`slides/snap.ts`, `Snapping`).

**Tools over the slide.** A tool that takes the mouse is not another case in
`Canvas.svelte`: it is a layer the canvas draws over the slide (`over`) and knows nothing
of. Paths are the first one (`PathLayer.svelte`, its maths in `slides/paths.ts`): a line
drawn by hand, a curve point by point, the points of a path edited. It works in points of
the slide; `DrawPath` and `SetPath` (`edit/path.rs`) fit the box around the curve and keep
the points in fractions of it. A turned element turns about the centre of its box, so a box
that changes must move for the rest to stay in place: `Rect::replaced` works it out, for
paths and for crops (`CropPicture`, `edit/crop.rs`). A crop is kept in points of the
picture's natural size, which the session has Typst measure (`Call::SlidesPictureSize`),
and is shown in percent.

The right button selects what is under it and opens the menu of what is selected
(`CanvasMenu.svelte`; the lists are in `stage/src/canvasMenu.ts`); in a text being typed it
is the menu of the word, with the rows and columns when the text is a cell's. A command on a
table leaves the caret in its cell, or the nearest left (`caret_in`, `edit/tables.rs`), so
that its panel (`CellPanel.svelte`) goes on being about the same place.

**Layouts and themes are edited on the same canvas.** Slide › "Edit layouts and
themes" selects a layout (or a theme) with nothing of it chosen:
`Selection::Elements` whose container is `Container::Layout` or `Container::Theme`.
Everything follows from that selection. The session sends the frames of that layout's
elements (`decker_typeset::slides::design_frames`) in `SlideShown`, and, in each
`SlideDelta` while it is edited, its page (`SlideDelta::design`): a presentation of one
empty slide that uses it, typeset apart (`SlideView::design_page`), so the slides' own
pages are not touched. The window's `SlideSource.design` names the layout shown;
`Canvas.svelte` builds its selections in that container instead of a slide's, so a
click, a rubber band, a drag, a nudge, an insert, a paste or a drop act on the
layout's elements with the same commands. The strip on the left lists the themes and
layouts (`DesignSorter.svelte`); with nothing chosen, the inspector shows the font,
size, colours and background of the layout or theme (`DesignPanel.svelte`, sent back
whole as `ChangeLayout` or `ChangeTheme`). The same command again goes back to the
slide shown before. The texts of a layout's elements are not typed on the canvas (the
letters are read from the slides' pages only); they are edited in the source. A click selects at once on screen
(`OpenPresentation.select` is optimistic for elements and slides); the session's answer
follows. While a selection is on its way, what the session says of an earlier one is
not shown.

Typing in a box happens on the slide itself, as on the pages of a document. A double
click on a text box, a shape, a table or a picture (or Enter on the one selected) puts
a caret in its text; a picture's text is its caption (an empty caption is not on the
page, so its caret is drawn once a letter is). Enter on a group types in the first
element inside it that has a text (`enteredBy` in `typing.ts`). From then on the canvas decides nothing about the text: a hidden field
takes the keyboard (and the input methods, as in `Pages.svelte`), the keys are named
as in a document (`slides/typing.ts` reuses `document/keys.ts`) and sent as
`SlidesInput`; a press, a drag, a double or triple click inside the box are sent as
points of the slide. The session answers with `SlideShown::text`: the caret and the
boxes behind the selected letters, in the box's own directions; `Overlay.svelte`
draws them in a group turned with the box (`rotate(angle cx cy)` about the centre of
its frame), the caret blinking while the keyboard is there. Escape, or a press
outside the box, leaves the text and selects the box. Bold, italic, underline and
strike are Stage's commands with Write's names and shortcuts; they send `Restyle`.
At a bare caret a `Restyle` changes no text: the session keeps the style with the
caret it was set at (`restyle_caret` in `slides/typing.rs`), shows it as the caret's
style (so the button is "on"), and the letters typed next at that caret take it; once
the caret moves, it is forgotten.

Just after a key, the caret is drawn where the letters were on the page last typeset,
until the new page arrives (a fraction of a second). Guessing where a letter goes
before Typst has set it would be wrong at the end of a line, in a formula, with
kerning; so the window does not guess.

### decker Talk: presenting with two windows

decker Talk (`kit/apps/talk/`) opens a presentation, or any PDF (start screen: open, recent,
a file dropped on the window, or the path on the command line) and presents it in two
windows: the **presenter's** (`Presenting.svelte`, drawing `parts/slides/Presenter.svelte`):
the moment the audience sees, the next moment (the next click, or the next slide), the
notes, "Slide 2 of 5 · click 1 of 2" (or "Page 2 of 6"), the clock and a timer, a strip of
the slides to go to and an overview (Tab, O); and the **audience's** (`Audience.svelte`):
only the moment, as large as fits, black around, with what is drawn over it.

What is presented is a **deck** (`ui/src/talk/deck.ts`): the moments in order, the picture
of each, the notes, the links. A decker presentation gives them through
`PresentationDeck` (opened by Talk, or followed while another window or program holds it),
a PDF through `PdfDeck`. A page of a PDF stands where a slide would (its moment is
`{ slide: rank of the page, click: 0 }`), so moving on, numbers and jumps are one logic for
both; only `Deck.showing` and `Deck.place` tell the host which it is.

The moments of a presentation are those of Stage's present mode (`slides/present.ts`: every click of
every slide of the talk, see "Visibility" below). Numbers count the slides of the
talk, so a slide in the handout only, or a draft, is skipped and has none there. The keys of a speaker have no modifier, so they are not shortcuts of the
registry: `talkKey` (in `present.ts`) reads the arrows, Space, Page Up/Down,
Home/End, digits then Enter to jump, B or `.` to black the audience; `letterCommand`
(`ui/src/talk/keys.ts`) the letters (W or `,` white, F freeze, R back to where I was, P or D
pen, H highlighter, E eraser, C clear, L laser, S swap screens, V presenter's view, T timer);
`talk/src/commands.ts` names the command each runs and the F1 page lists them all
(`SPEAKER_KEYS`). Escape puts the tool down first, and ends the talk when none is in hand.

**How the two windows stay in step: through the session.** Only the presenter's
window opens the presentation or the PDF. Each time what the audience is to see changes,
it sends `TalkShow` with a `Presenting` (`decker-session/src/slides/presenting.rs`): what
is shown (`Showing::Slide { slide, click }` or `Showing::Page { page, part }`), the cover
(`Nothing`, `Black`, `White`) and where the speaker points, if the laser is on. The host
keeps it beside the session (`decker-host/src/talk.rs`, never in the presentation) and
pushes it as `Event::Presenting`. The audience's page has `?audience=<session>` in its
address; it sends `Follow` once (answered with what the session holds, the moment shown
now and the ink so far; see "Windows on one session" below), then shows each
`Presenting` pushed, asking the page of the moment as the presenter's does
(`ui/src/talk/following.svelte.ts`). It never closes the session.

**Freeze** (F) keeps the audience on the moment it sees while the presenter looks
elsewhere: the presenter's window simply stops telling the host anything new, and shows
"the audience sees" in place of the next moment. **Back to where I was** (R) returns to the
moment before the last jump (a number, Home/End, the strip, a link), and again comes back.

- In the app both windows share the one `Host` of the app, and Tauri gives a push to
  every window. `open_audience` makes the second window, full screen on a screen that
  is not the main one when there is one.
- In a browser, the audience is a second tab opened by the "Audience window" button.
  `decker serve` keeps **one host for all tabs**: a tab hears the pushes of the
  sessions it opened or follows (`Follow`), no others, and the sessions it
  opened are closed when it leaves.

A slide comes in as its transition says (`Screen.svelte`, `comingOf`): `Cut` at once,
`Fade` fading over the slide before for its duration, `Push` sliding in from the right
while the slide before leaves to the left. The next click of a slide plays its builds
(below, "Playing a click"); going back, or jumping, shows at once, and so does everything
when the system is asked for less motion.

Videos play over their place, those inside a group too (`videosAt` places them by the
group's box and turn). In the app they play from their file through Tauri's asset
protocol. In a browser `decker serve` gives them on the port of its web socket:
`GET /media/<session>/<path>` (`decker-cli/src/media.rs`) answers only with a file
inside the folder of a presentation open under that number
(`Host::presentation_file`: the path is followed to where it really is, links and
`..` included, and must still be inside the folder), refuses a request a page of
another site makes, and gives parts of a file (`Range`) so a video can be played from
its middle.

**The pointer and the ink.** The laser (L tapped, or held while pointing) sends where the
mouse is on the slide of the presenter's view with the moment (`Presenting.pointer`, in
thousandths of the slide's width and height, so it lands at the same place on any screen);
the audience sees a red dot there. The pen, the highlighter and the eraser draw on the slide
of the presenter's view (`parts/talk/InkInput.svelte`, mouse, stylus with its pressure, or a
finger) and each change is sent as `TalkInk` (`InkChange`: the place, a slide or a page,
and `Start`, `Extend`, `Undo`, `Erase`, `Clear`); the host keeps the strokes per place
for the session and pushes each change as `Event::Ink`, and the audience's window draws
the same (`parts/talk/InkLayer.svelte`). Points are in ten-thousandths of the slide's width
and height with the pressure, sent once a frame while a stroke is drawn. Ink is never
saved: it belongs to the talk, as in the old decker, and goes with the session. A small
toolbar of the tools shows over the slide while the mouse moves, and hides when it rests.
Colours and widths: six pens, four highlighters, three widths.

The notes are shown with their styles; a formula in them is shown as written, not typeset
(typesetting notes would need a page of their own from the session for each slide).

**Presenting a PDF.** The host opens a PDF as a session of its own kind
(`OpenedKind::Pdf`, `decker-host/src/talk.rs`), and gives each page as an SVG picture
(`PdfPage`, `decker-typeset/src/pdf_pages.rs`), like the pages of slides: the windows show
both the same way, and nothing of a PDF engine runs in the page. The pages are read and
drawn by **hayro** and **hayro-svg** (pure Rust, Apache-2.0), already in the build as the
PDF reader of Typst: no C library, no JavaScript worker, nothing fetched (fonts and CMaps
are inside the crates). The old decker used pdf.js in the page; a second PDF engine in
JavaScript, with its worker and CMaps to ship and serve, would have duplicated what the
Rust side already has. pdfium and MuPDF were set aside (a C++ build, and AGPL for MuPDF).
Tried on Beamer (pdflatex: Madrid theme, formulas, TikZ shading and transparency, pgfplots)
and a PowerPoint deck exported by LibreOffice (chart, gradient, rounded box, accented
letters, ligatures): the pages are not told apart from pdfium's by eye. A page takes 2 to
60 ms and 50 to 330 KB of SVG. Known limits of hayro: CID fonts with a CMap other than
Identity are not drawn, nor JPEG 2000 pictures (the feature is not turned on).

- The links of a page (`/Annots`: `/URI`, `/GoTo`, `/Dest`, named destinations) are read
  with the layout (`PdfLayout`) and laid over the page as buttons when no drawing tool is
  in hand: a page link jumps (and R comes back), an address opens in the browser
  (`OpenAddress`).
- **Notes** come from the file beside the PDF, `talk.notes.md` for `talk.pdf`, as in the
  old decker viewer: a `# 3` heading starts the notes of page 3. The presenter edits the
  note of a page in place (`PdfSetNote`), and the file is written again with every page's
  note (`decker-host/src/pdf_notes.rs`).
- **Beamer's notes on a second screen** (`show notes on second screen=right`): a page
  much wider than a slide (more than 2.3 times as wide as high) is cut in two; the
  audience sees the left half, the presenter reads the right half as the notes (a
  picture), and the button "Notes on the right half" switches it by hand.

**Screens.** In the app the presenter's window asks the screens (`screens`, in
`talk/src-tauri/src/lib.rs`) and `chooseLayout` (`ui/src/talk/screens.ts`, tested) puts
the presenter on the main screen and the audience full screen on the largest other one.
S swaps them, and the choice is remembered for that set of screens (their names and
sizes), so the projector of a room is found again. With **one screen** the window shows
what the audience sees, full screen, the pen still in hand; V shows the presenter's view.
In a browser the screens are not known: the audience's window is a tab.

**Rehearsal.** "Rehearse" counts the time spent on each slide (`ui/src/talk/rehearsal.ts`)
and keeps it for that file (in the window's storage); at the next talk the bar says how
far ahead or behind the rehearsal the talk is on reaching each slide.

**Presenting from decker Stage.** F5 presents from the first slide, Shift+F5 from the
slide shown, with Talk, on the presentation as Stage has it, unsaved changes included,
and an edit made in Stage during the talk shows at once. Talk does not open the file: it
works on **Stage's own session**.

- In the app Stage starts the `decker-talk` program found beside its own
  (`stage/src-tauri/src/talk.rs`: the same folder, or `decker Talk.app` beside
  `decker Stage.app`) as `decker-talk --follow 3 --from 12`, with its standard input
  and output joined to Stage. Talk then has no host of its own: its windows' calls go
  through that pipe to Stage's host, and the pushes of the session come back
  (`decker-host/src/pipes.rs`: `serve_child` on Stage's side, `Remote` on Talk's, the
  frames of `decker serve`). The pipe belongs to the two programs: nothing else on the
  computer can reach it, unlike a port.
- In a browser Stage opens Talk's page in a tab (`?serve=…&follow=3&from=12`, the page's
  address given by `?talk=` or Talk's development server), which follows the session
  on the same `decker serve`.
- At the end Talk sends `Tell` with `WindowRequest::Presented { slide }`: Stage shows the
  slide the talk stopped at (`stage/src/talk.ts`), and Talk goes.
- When Talk is not found beside Stage, Stage says where it looked and presents in its
  own simple mode (`parts/slides/Present.svelte`), which Mod+Enter also opens.

### Builds: a slide click by click

**The model.** A slide is a sequence of clicks, 0 to N; click 0 is the slide as it comes
in, and N is the highest click of its elements' builds (`Slide::last_step`). Every build
is a `Step` of an element (`decker-slides/src/animation.rs`): at a click it sets some of
the element's look (place and size, turn, opacity, fill, colour of its text) and says
how it gets there: its duration, delay and easing, whether it starts with the step
before or after it (`Trigger`), and its rank among the steps of its click (`order`).
How an element looks at click n is `Look::at(n)`: its own rectangle and turn, with every
step up to n made in order. So the usual effects are all steps:

| Effect | Steps |
|---|---|
| Appear at click n | opacity 0 at click 0, opacity 1 at n |
| Disappear at n | opacity 0 at n |
| Emphasis (`color_at`) | fill or text colour (or opacity) at n, and back at a later click if wanted |
| Move, grow, turn | rectangle or rotation at n, played from the look at n−1 |

There is no separate "effect" type to keep in step with these: a PowerPoint fly-in is a
step whose rectangle starts off the slide; the PowerPoint export and import map steps to
and from entrance, exit, motion path, grow, spin and colour effects
(`decker-convert/src/pptx`). A group's steps change it whole; its elements keep steps of
their own.

**Revealing part by part**: `ElementAttrs::reveal` (`decker-slides/src/reveal.rs`), a
`Reveal { by, from }` that shows an element's parts one a click from click `from`: the
paragraphs of a text box or a shape, the rows or the columns of a table, or the steps of
a Typst element (`Steps(count)`); in the file, `reveal = { by = "rows", from = 1 }`. From
click 0, the first part is there as the slide comes in. The typesetter hides the parts not reached with Typst's
`hide` (they keep their room, so nothing jumps; the header rows of a table are always
there), and writes `#let step = k` before a Typst
element's markup, so that a CeTZ plot adds a curve a click (`if step >= 2 { plot.add(...) }`).
A formula revealed term by term is left out: the old program did not do it either, and a
formula is cut in terms only by marks inside its math; a Typst element with `step` does it.

**Notes keep their numbers.** decker numbers the footnotes of slides itself, across the
slides, those of elements not yet shown counted: a note has one number at every click.

**Playing a click.** A slide with builds is drawn in **layers**, asked once with
`SlidesLayers` (`decker-typeset/src/slides/layers.rs`): the elements that no build
touches, a run of them at a time, as pictures of the whole slide; each element with builds
alone, unturned, on a picture of its size with a margin around it, one picture for each
*state* (its size, its colours, the parts revealed: what cannot be had by moving a
picture); and the notes at the foot, one picture for each set of them. A slide without
builds stays one picture (`SlidesPresent`).

What happens is worked out once, in the shared front end (`ui/src/slides/timeline.ts`):
`playsOf` gives the changes of a click with their start and length (the steps in their
order; the first on the click, one "with" the step before starting with it, one "after"
when it ends, each then waiting its delay), and `playingOf` how each element looks sixty
times a second: its place, turn and opacity, and how far one picture has faded into the
next. `parts/slides/LayeredSlide.svelte` puts each picture at the look of the click and
gives the instants to the browser (Web Animations), which only joins them. The page always
describes the end of the click: when an animation ends, or is cancelled by the next click,
what is left is right. `Screen.svelte` shows a slide this way for decker Talk's windows,
Stage's present mode and the preview of the timeline, so a build plays the same everywhere;
`SlideVideos.svelte` moves a video with its picture.

**The canvas at a click.** Under the canvas of a slide with builds, a bar goes from "Everything"
to each click (`SlideCanvas.svelte`). At a click the canvas draws the layers and takes the
elements where they are then (`slides/clickView.ts`, a `SlideSource` over the
presentation's own); a drag is sent as `PlaceAt { click, rects }` and a turn as `RotateAt`,
which change the element's build at that click, or add one. Typing leaves the click.

A PDF has no time: the talk's PDF is one page a click, the handout one page a slide at its
last click. PowerPoint has the reveal by paragraph as its own; a table or a drawing revealed
part by part comes whole there, with a remark. A resized box with words fades from the
words at one size to the words at the other: they are set again, not stretched.

### Slides and layouts from another presentation

Slides do not stand alone: they name pictures, works, notations, layouts and themes, and are
drawn for one size of slide. Three layers bring them over, each with what it knows:

1. **The model** (`decker-slides/src/reuse.rs`): a `Brought` is slides with the layouts and
   themes they use, or a whole design with no slide. It says what it needs (`Needs`: files,
   works, acronyms, formula sources), takes other names for them, and fits itself to another
   size of slide. The commands (`edit/reuse.rs`) match layouts and themes by name. With *our*
   look, a layout we lack comes in our theme; with *theirs*, one already here unchanged is used
   again and one whose name is taken is numbered ("Content 2").
2. **The session** (`decker-session/src/slides/{reuse,carry}.rs`) copies what is needed into the
   folder. Nothing there is replaced: a file whose name is taken gets a number, a work whose key
   is another work's gets a new key, and the slides follow. A notation is one meaning in a whole
   talk, so ours stays and the person is told (`Carried`). A name that leads out of the other
   folder is not followed: a talk received from someone could otherwise take a file of the
   computer along. Undo takes the slides away; the files copied and entries added stay, as a
   picture taken in does.
3. **The host** (`decker-host/src/reuse.rs`) reads the other presentation for the time of a call,
   from a private copy, so it may be open elsewhere; a PowerPoint file is imported to one.

A **file of layouts** (`.dkl`, `Kind::Layouts` of `decker-container`) is a presentation without
slides, packed as the other files are. Everything above serves it unchanged, and any presentation
can stand in for one. Installers should register `.dkl` beside `.dks` ("decker layouts"); opened
directly, it is refused for now with a sentence that says to apply it.

While a layout is edited, the places of its slides are outlined on the canvas
(`ui/src/slides/places.ts`) and set in the panel. Moving one changes the slides added after, not
those that are there, whose boxes have places of their own.

### Visibility: the talk and the handout

A slide's visibility (`decker_slides::Visibility`, `SlideAttrs::visibility`) says
where it is shown. A presentation is made into two outputs (`decker_slides::Output`):
the **talk** (decker Talk, Stage's present mode, the PDF of one page a click) and the
**handout** (the PDF of one page a slide).

| Visibility | In the talk | In the handout | In `presentation.toml` |
|---|---|---|---|
| `Everywhere` (the default) | yes | yes | no key |
| `TalkOnly` | yes | no | `visibility = "talk"` |
| `HandoutOnly` | no | yes | `visibility = "handout"` |
| `Draft` | no | no | `visibility = "draft"` |

A file of before, with `hidden = true`, still opens: the slide is a draft, written back
with the new key.

**Numbers count the slides of the output being made.** `{{slide}}` and `{{slides}}`
are talk numbers in the talk and handout numbers in the handout, so a slide can have
two numbers. The editor (the canvas, the thumbnails) shows a slide's talk number when
it is in the talk, else its handout number; a draft shows none (`editor_number`, and
`editorNumbers` in `slides/visibility.ts`).

**How it is typeset: the output is an option of the compile.**
`decker_typeset::slides::Options::output` is `None` for every slide, numbered as in
the editor, or `Some(output)`: then only the slides of that output are written, and
numbered among themselves (`Variables::of`). There are three compiles, each kept as
long as it is worth it (`decker-session/src/slides/view.rs`):

| Pages | Output | Kept | Used by |
|---|---|---|---|
| one a slide | none (all) | until the next change | the canvas, the thumbnails, the PDF "everything, drafts too" |
| one a click | the talk | until the next change, made when first asked | present mode, decker Talk, the PDF of the talk |
| one a slide | the handout | not kept: made at each export | the PDF of the handout |

Each PDF is then the whole of its compile; an output with no slide gives no PDF but a
sentence that says why. A fourth, `SlidesPdf::Notes`, is for the speaker: a sheet of A4 for
each slide of the talk, the slide above and its notes under it
(`decker-typeset/src/slides/notes_page.rs`). Stage's File menu has the PDFs ("Export the handout as
PDF (one page per slide)", "Export the talk as PDF (one page per click)", "Export
everything as PDF, drafts too"); the terminal has `decker typeset talk --of
handout|talk|everything|notes` (handout by default; `--notes` also writes the file of notes
Talk reads beside a PDF). The same outputs are written as pictures or as a Typst project
(`decker export talk --to svg|png|typst`, `decker-session/src/slides/outputs.rs`). The window asks for one with
`Call::SlidesExportPdf { of: SlidesPdf }`.

**In Stage**, the slide's menu in the sorter and the slide's inspector offer the four
values ("Talk and handout", "Talk only", "Handout only", "Draft"); a thumbnail of a
slide not shown everywhere has a small mark (T, H or D, with a tooltip), and a draft is
drawn pale. "Draft" in the menu toggles between draft and everywhere.

**PowerPoint** has one switch, a hidden slide (`show="0"`), skipped when presenting and
printed by default. The export hides the slides not in the talk (`HandoutOnly`,
`Draft`); the import reads a hidden slide as `HandoutOnly`. So a draft comes back in
the handout only, and a slide in the talk only comes back everywhere.

**A drawing** in Write is a presentation of one slide: it is typeset with no output, so
its visibility never matters, and nothing in Write offers it.

## The path of an edit

What happens when a letter is typed in decker Write:

1. The window sends what the person did, as it is: `Request::Input(Input::Type("a"))`.
   It does not know what the key means.
2. The app passes it to the **session** of that file (`decker-session`), which puts it
   in the queue of the session's thread and returns at once.
3. On its thread, the session works out what the input means where the selection is
   (`open/input`): here, the command `Command::Insert`. The command (`decker-doc`)
   builds **operations** and applies them; what undoes them goes on the undo stack
   (letters typed in a row share one step). The revision number of the document goes up
   by one, and the caret moves after the letter.
4. When its queue is empty, the session typesets (`decker-typeset`, next section) and
   runs the checks. Three keys pressed while it was busy are typeset once.
5. The session sends an `Event::Delta`: the pages that changed, the diagnostics, the
   word count, whether the document is modified, with the revision number they belong
   to; then an `Event::Shown`: where to draw the caret and the selection on those
   pages.
6. The window draws the delta. If it carries an older revision than one already shown,
   it is ignored.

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

## The log and the diagnostics

There is one mechanism, for Rust and the windows, the apps and the command line
(`decker-host/src/diagnosis/`, whose `mod.rs` lists its files; [how to use it](diagnosing.md)).

- **`log`, not `tracing`.** Every crate says what it does through the macros of the `log` crate, and one
  writer of our own (`journal.rs`) puts the lines in the files. `tracing` offers spans (which session,
  which call) and filters by module; but a session is one thread here, so the thread says which
  session a line is about, and a call is timed in one place (`watch.rs`). In exchange `log` is one small crate
  that our dependencies already bring, and the subscriber `tracing` needs is several more; the files, their limits and the privacy rules would have been ours to write either way.
- **The windows write in the same files**, through the backend: `ui/src/diagnosis/` watches the errors, the
  calls and the keys of a window. `startDiagnosis` is the first thing each `main.ts` does.
- **Privacy is held in one place** (`private.rs`), which every line passes, not at each log point.
- **Off, it costs nearly nothing**: a `debug!` reads one number. In a window, keys and calls are counted,
  and nothing is written.
- **Panics.** Those of a call or of a session are caught (`watched`, `guarded` in the workers): the
  person is told, with the path of the report, and goes on; the session offers what was not saved.
  One on the thread that draws ends the app, which `decker-shell` starts again once. An app that
  vanished left its mark in `logs/running`, a file it holds locked while it runs: the next start sees it.
- **`decker-shell`** holds what the three Tauri programs share around their windows: starting the log,
  the inspector in debug mode, the events of the windows, the proper end. A new app calls
  `decker_shell::start` and `decker_shell::run`.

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
(`Call::Source`) unless the keyboard is in it, so that text is never replaced under
the fingers. A source that cannot be read changes nothing and is reported.

## Inside the session

`decker-session` is read in this order:

| File | What it holds |
|---|---|
| `folder.rs` | The files: reading, saving without ever leaving half a file, the recovery copy |
| `companions.rs` | The notations and bibliography files of the document |
| `history.rs` | Undo and redo |
| `view.rs` | The pages, and which of them changed |
| `check.rs` | The checks of the document |
| `count.rs`, `complete.rs` | Word counts; completion after `@` and in formulas |
| `open/mod.rs` | `OpenDocument`: all of the above put together, as plain calls |
| `open/input.rs`, `input/keys.rs`, `input/mouse.rs` | The selection, and what each key and click does |
| `worker.rs` | `Session`: the thread, which only carries messages to an `OpenDocument` |
| `project.rs` | A Typst project (see below) |
| `slides/` | A presentation: `OpenPresentation` and `SlideSession` (see below) |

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
   what decker carries (the fonts of `typst-assets`, and the Typst packages of
   `packages/preview/`, embedded by `build.rs` and read in `src/packages.rs`). A package
   that is not carried is refused with a message, never fetched.
   `definitions.typ` is imported by the source (`#import "definitions.typ": *`) and its
   module is handed to `decker.styled-block` and `decker.styled-text`, which call the
   function named like the style. When Typst refuses one of these files outside a block,
   `typeset` leaves the file out and reports it (`Typeset::file_problems`).
4. `typeset`: if Typst refuses a block, that block is set aside, shown as a red box, and
   the rest is compiled again.
5. `geometry`: the compiled pages are read back to know where each character of each
   text is: that is how the caret is drawn and how a click finds its place.
6. `output`: pages as SVG for the window, PDF for export.

## From a presentation to its pages

A presentation takes the same road, through `decker-typeset/src/slides/`, with the
same words (`write`, `Written`, `typeset`, `Typeset`, `Options`):

1. `slides::write`: one page a slide, or one a click (`Pages::Slides` for the canvas
   and handouts, `Pages::Clicks` to present from: `Look::at(click)` of
   `decker-slides` says what each element looks like then). Each element is
   `slides.element(x:, y:, width:, height:, rotation:, [what it is])`; a group's
   elements are placed inside its box. The layout's elements (the theme's footer)
   come first, their `{{slide}}`, `{{section}}`… filled in (`variables.rs`; numbers
   count the slides of the output made, see "Visibility" above). With
   `Options::output`, only the slides of the talk or of the handout are written. The look
   of a text box comes from its paragraph, then its placeholder, then the layout and
   theme (`text.rs`).
2. The texts inside elements are written by the document's own writer of texts
   (`write::TextWriter`), so citations, notes, formulas and acronyms are printed as in
   a document; the notations and the bibliography come in the same `Options`.
3. `template/slides.typ`: how a slide looks, served as `/slides.typ`; it uses the
   small functions of `decker.typ`.
4. `slides::typeset`: an element Typst refuses is set aside wherever it is drawn,
   shown as a red box, and named by its slide in a `Diagnostic`
   (`Typeset::diagnostics`). A preamble or notations Typst refuses are left out.
5. `slides::frames`: where each element's frame is on its page, for the canvas. It is
   worked out from the model, not read from the pages: a page has the slide's size and
   no margin, and an element is placed exactly at its rectangle, so the rectangle *is*
   the frame. `slides::hit` gives the element a click selects.
6. `slides::geometry`: where the letters of the texts of a slide are, for the caret.
   This one *is* read from the page (only Typst knows where it broke the lines), by the
   document's own reading (`geometry/read.rs`, given `Traces` instead of a document's
   `Written`), and answered by the document's own `Geometry` (caret, stretch, hit,
   line, vertical), one for each element: an `ElementGeometry` only translates the
   names of its texts. What an element with text holds is written in a labelled box
   (`slides.own`, label `decker-e-<id>`); the reading takes the turn away at that box,
   so the places of a turned element are given in its own directions.
7. SVG and PDF come from `Compiled`, as for a document. `decker typeset` and
   `decker check` tell a presentation by the `presentation.toml` in the folder.

## Versions and working with others

A *version* is the folder of a document as it was when the person chose "Save a
version". Underneath it is a git commit (`decker-history`, through the `git2` library:
no git program is needed), but git's words stay in that crate.

| The person does | The host answers (`decker-host`) | Which calls |
|---|---|---|
| Save a version | `versions.rs`: saves the document, then the folder as a version | `Versions::save` |
| Compare | reads the text of the version, sends it to the session | `OpenDocument::show_changes_since` |
| Go back | keeps the present as a version, restores, reads the files again | `Versions::restore` |
| Share, Send | `sharing.rs`: names the shared place, sends the versions | `Versions::share_with`, `send` |
| Receive changes | fetches, asks the session what differs, shows it, saves a version | `Versions::fetch`, `incoming`, `OpenDocument::receive` |

Two things are worth knowing before changing any of it:

- **Comparing and receiving are tracked changes, not a view of their own.** The older
  text (or the co-author's) is read as a document; `decker_doc::diff` gives our
  document with what differs marked; `Editor::rewrite` turns the open document into
  it as one command. The person accepts and rejects in the panel of changes, and one
  undo removes the marks.
- **git never merges `document.md`.** When both sides changed the document,
  `decker_doc::merge` (`diff/merge.rs`) brings their changes into ours block by block;
  where both changed the same paragraph, theirs is shown as a change to ours. Other
  files (pictures) are copied from them unless we changed the same file.

Talking to the shared place is done on the thread of the call, around questions put
to the session: the session itself never waits for the network.

## Other formats

Everything about other formats is in `decker-convert`, one module a direction:

| Format | Out | In |
|---|---|---|
| Typst | `typst_project` (a folder Typst alone can typeset) | `from_typst` (Typst written by hand) |
| LaTeX | `latex` | `from_latex`, on the reader `decker-tex` |
| Word | `docx` | `from_docx` |
| pandoc Markdown | `pandoc` | `from_pandoc` |
| PowerPoint (presentations) | `pptx` | `from_pptx` (PowerPoint's, LibreOffice's and decker's files) |
| HTML (the clipboard) | `html::write` (a fragment) | `html::read` (a page or fragment: Word, browsers, Google Docs) |

The clipboard is not a file format but uses the same crate: `html` writes the selection as
an HTML fragment and reads the HTML of other programs as blocks, so that both are tested
without a browser. The session knows nothing of HTML (it does not use `decker-convert`):
the host (`decker-host/src/clipboard.rs`) turns the selection the session gives
(`OpenDocument::copied_parts`) into HTML, and HTML into blocks that go to the session as
`Input::PasteBlocks`. The window only carries strings and bytes (`pastedRich`, `copyRich`
of the backend; the decision what a paste does is `ui/src/document/clipboard.ts`).

PowerPoint is the one format for presentations: `pptx` writes a `decker_slides`
presentation and `from_pptx` reads one, sharing with Word the zip, the XML, the
relationships, the sizes of pictures and the formulas (`docx/omml`). Placeholders are
written on the masters and layouts, so a file edited in PowerPoint keeps its themes;
builds and transitions are PowerPoint's own. On the way in, what a theme or a layout
already says is not repeated on the slide.

Formulas have their own modules under `math`: `latex` and `omml` write a formula (Typst
math) as LaTeX and as Word's math, `from_latex` and `from_omml` read them. Typst's own
parser reads the formula, and Typst's own table of symbols (`math/symbols.rs`) names
them, so that nothing about Typst math is written twice.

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

The LaTeX importer is checked on real papers: `kit/tests/arxiv/` holds the list of
papers, the results of the code the Kit replaces, and `run.sh`, which makes the same
table with the Kit.

## Typst projects

A path that ends in `.typ` opens a *project*: Typst source with no decker document
behind it. It has a session of its own kind (`decker-session/src/project.rs`), much
smaller, that sends the same events; the host keeps projects beside the documents
(`decker-host/src/project.rs`) and answers the few calls that mean something for
them (source, save, pages, PDF). The window shows the source editor beside pages
that are only looked at.

## The session of a presentation

A folder with a `presentation.toml` (or that file) opens a presentation. Its session
is in `decker-session/src/slides/` and is built like the document's, from the same
parts wherever they are not about documents:

| Shared with documents | Its own |
|---|---|
| `folder.rs`: saving without half a file, the recovery copy, pictures taken into the folder, the dates of the files | the file is `presentation.toml`, read and written by `decker_slides::format` |
| `companions.rs`: the notations and the bibliography | the selection is `decker_slides::edit::Selection` (slides, elements, or text) |
| the clock, the pause that ends a run of typing, `Outside` | undo and redo of the presentation's transactions (`slides/history.rs`) |
| the shape of the thread: requests, typesetting when the queue is empty, recovery now and then | `slides/view.rs`: pages reported **by slide** |
| the `Event`s it sends: `Refused`, `Saved`, `Outside` | `Event::SlideDelta` and `Event::SlideShown` instead of `Delta` and `Shown` |

What differs, and why:

- **The keyboard is on this side only inside a text.** A window of slides sends
  editing commands (`decker_slides::edit::Command`) and selections as they are: what a
  click on the canvas selects is found from the frames the session sends
  (`SlideShown::frames`, worked out from the model by
  `decker_typeset::slides::frames`). While a text is typed, it sends keys and clicks
  (`SlideInput`, `slides/typing.rs` and `typing/keys.rs`): the session moves the
  caret from where the letters are on the page as last typeset (the geometry of the
  slide shown is read once after each typesetting and kept), and types, deletes and
  splits with the editor's commands. Each input is answered by a `SlideShown`, whose
  `text` says where to draw the caret and the selection; a turned element's caret is
  given unturned, with its frame's rotation to turn it by. A click on a turned box is
  turned back by its frame (`Frame::unturn`) before it is looked up. Letters typed and
  deleted in a row are one step of undo.
- **Pages are reported by slide.** The presentation is typeset one page a slide; a
  page is sent again only when its drawing changed, and kept by the window under its
  slide's id. A slide moved in the sorter is not sent again; typing on one slide of a
  hundred sends one page. Typst's fingerprint of a page changes when a slide is added
  anywhere, so when it changes the page is drawn and its drawing compared (without the
  labels of texts, which are numbered across the whole presentation).
- **What Typst refuses stays aside while it is unchanged.** An element Typst refused is
  not tried again at every change (each try costs a compilation) until it is edited,
  the preamble changes, or a file of the folder does.
- **Presenting asks for a page.** `SlidesPresent` gives the page of a slide at a click;
  the talk is then typeset one page a click, kept until the next change. A slide not
  in the talk has no such page.
  What decker Talk presents and draws (`TalkShow`, `TalkInk`) is kept by the host
  (`talk.rs`), not the session: nothing of the presentation changes.
- **The source is the file.** `SetSource` reads the text of `presentation.toml` and
  changes the open presentation into it (`Editor::rewrite` in
  `decker-slides/src/edit/rewrite.rs`): the slides that did not change keep their ids,
  so their pages are not drawn again.

In the host, `decker-host/src/slides.rs` keeps presentations beside documents and
projects, as `project.rs` does projects. The calls that start with `Slides` are a
presentation's own (`SlidesInput` carries the keys and clicks of a text); `Close`, `Save`, `Reload`, `ShowAll`, `Source`, `SetSource`,
`Recover`, `SetAuthor` and `AddPicture` serve both. `Reply::Opened` says what was
opened (`OpenedKind`). The slide types that have a document's name are renamed in
TypeScript (`SlideCommand`, `SlideSelection`, `SlidePosition`…).

## Languages and spelling

The language of a text is a BCP 47 tag with its region (`en-GB`, `fr`), in three places, the
nearest winning: the document (`Metadata::language`, written `language = "en-GB"` in the
header of `document.md`), a block (`BlockAttrs::language`, written `lang="fr"` among the
braces of the block or in a `::: {lang="fr"}` wrapper) and a run of words
(`CharStyle::language`, written `[words]{lang="fr"}`). The tag `zxx` means "no language, do
not check". A run's language is not a look: "Clear formatting" keeps it, as it keeps a
link. It is set with `StyleChange::Language` (command `Restyle`) for words and
`Editor::set_block_language` (command `SetBlockLanguage`) for a block; both undo as any
edit. The typesetter writes `text(lang:, region:)` for the document (`setup.rs`), a block
(`blocks.rs`) and a run (`inline.rs`); the region is no longer dropped. The words decker
prints ("Figure", "Contents", the "and" of authors, months) follow the language of the document
(`decker-layout/words`, six languages, how to add one in `en.toml`); a name set in the layout
wins. A new document takes its language and paper from the system's locale
(`decker_layout::starting_for`, sent by the window in `Call::Create`). Every conversion in
`decker-convert` keeps the languages of the document, blocks and words through one table
(`languages.rs`: babel, polyglossia, Word); an unknown tag is reported where a format cannot
write it. Presentations get the region too; their text boxes carry runs with
languages like any text. The design is `docs/dev/language.md`.

`decker-spell` knows nothing of sessions or windows: given a Hunspell dictionary (found in
the person's folder, the system's, or the built-in ones), it answers `check(text, language)`
with the ranges of misspelt words, `suggest`, and reads and appends the two word lists
(`spelling.txt` of a document, `words.txt` of the person).

The session (`decker-session/src/spelling.rs`) does the rest. It keeps, for each text of
each block, the text as last checked and the misspelt ranges; when a delta is built, only the
texts that differ are checked again. What is not language (formulas and other atoms, code,
deleted text, other languages) is blanked first so that offsets stay true. The delta carries
`misspelt`: only the blocks whose result differs from what the window was last told, as
ranges of `Position` offsets, plus the languages that have no dictionary (said once). The
window draws squiggles from the geometry it already has. Questions and actions are calls
(`Suggest`, `ReplaceWord`, `IgnoreWordOnce`, `IgnoreWordInDocument`, `AddWordToDictionary`,
`SetSpelling`, `Languages`, `Squiggles`, `DictionaryFolder`; `decker-host/src/spelling.rs`).
Presentations use the same engine (`Checker`, generic over the owner and the site of a text):
`slides/spell.rs` feeds it the text of boxes, cells, captions and notes, and the slides delta
carries `misspelt` addressed by slide, element and part. The same calls serve both kinds: `Suggest`
and `ReplaceWord` take a `SpellPlace` (a document position or a slide site), the host routes by the
kind of the open session, and `Squiggles` for a presentation means slide ranks.

The window of Write keeps the reported ranges (`apps/ui/src/document/spelling.ts`, `spell.svelte.ts`)
but not their geometry: a moment after the pages change it asks `Squiggles` for the boxes of the
misspelt words on the pages it shows (the same `Geometry::stretch` as a selection), and draws them
in `Pages.svelte`, leaving out the word the caret touches. Right click and the menu key open
`PageMenu.svelte`; the languages are chosen in `LanguageMenu.svelte`. The environment variable
`DECKER_CONFIG_FOLDER` replaces the person's settings folder (word list, dictionaries), for tests.

## One file or a folder

A document or presentation is **one file** by default, `.dkw` (decker Write) or `.dks`
(decker Stage); a folder is still allowed everywhere a file is. Everything that takes a path
(the host's Open, Create, Import, Join and Save as; `decker typeset|export|check|import|host`;
Python `decker.open`) takes both. The code is `kit/crates/decker-container`, and the host,
the command line and Python use only it ("where the document lives").

**The file** is a zip of exactly the folder's contents, `.git` included, so versions and
sharing travel with it. The first entry is `.decker`, stored, a line like
`decker-file 1 document`: it names the kind and the format version (a higher number is
refused as "made by a newer decker"). Entries are sorted and dated 1980, so the same folder
always gives the same bytes. Pictures, fonts, PDFs and git objects are stored; the rest is
deflated. Left out of the zip: recovery copies, temporary files, `.DS_Store`, git lock files,
symlinks.

**Opening** unpacks to a per-person working folder: `$DECKER_CONFIG_FOLDER/open`, else the
local data folder (`%LOCALAPPDATA%\decker\open`, `~/Library/Application Support/decker/open`,
`$XDG_DATA_HOME/decker/open`). Each file gets `<hash of its path>/` holding `lock`,
`work.json` (what the file was when unpacked) and `<name>/`, the folder the session works on,
unchanged: the session knows nothing of zips. The working folder is outside the document, so
no pack can contain itself.

**Saving** is the session's save, then a repack: write `.<name>.<pid>.decker-tmp` beside the
file, flush it to disk, rename it over the file (retried on Windows, where a virus scanner
may hold it). A failure leaves the old file whole and the temporary file removed. Versions,
sharing (Send, Receive) and drawings also repack, so the file is never behind the working
folder after an action that changes history. The whole file is rewritten each time; an
incremental zip was left out as not needed at these sizes.

**Two protections.** The lock is an operating-system file lock on `<hash>/lock`: opening the
same file twice reports it is open already (it cannot be silently half-shared); a crash frees
the lock by itself. The file's length and modified time are noted at unpack; at save, a
different stamp means someone else changed it, the save stops and the window asks (replace
their version, save a copy, keep working). A missing file is made again.

**Crashes and tidying.** The session's recovery works as for a folder, in the working folder.
Opening the file again after a crash reuses a working folder holding unsaved work (a real
recovery copy, or contents that differ from the last pack) and otherwise unpacks afresh.
Closing a saved file removes its working folder. Once per run the leftovers are swept: only
folders that are clean, unlocked and not in use are removed, never unsaved ones.

**Smaller choices.** Talk and the read commands of the command line open a private read-only
copy (`Working::view`) so they never take the lock. The macro consent is asked once per
*file path* (`DECKER_FILE`); `DECKER_FOLDER` is the working folder, and a document's own
`macros/` lives in it and travels at the next save. "Open macros folder" opens the working
folder's. Save as converts file to folder and back, keeping history; the ending decides, and
the box adds `.dkw` or `.dks` when none is typed. Export boxes take the right filter and
ending, except the exports that write several files (LaTeX, Typst, Markdown), which take a
folder name.

**Flaws found on the way.** The old Save as dropped `.git`, so a copy lost its versions: both
kinds now keep it. A working folder inside the document would have been packed into itself.
Comparing only file times missed an edit by hand in the working folder, so cleanliness also
compares a checksum of the contents. Not done: no incremental save, no encryption, no
"reveal working folder" button, and macOS passes a double-clicked file by Apple event, which
the apps do not handle yet.

## The files of a document

A document is a folder (or, packed, a `.dkw` file of it: see above):

```text
my-paper/
  document.md      the text: a TOML header, then Markdown, one sentence per line
  references.bib   the bibliography
  notations.toml   the notations and acronyms
  definitions.typ  Typst definitions: `#let`s for formulas, functions that style
                   paragraphs and characters (a function `note` is the style "note")
  fonts/           font files (.ttf, .otf) the layout and the definitions can name
  figures/         the pictures, and the drawings (folders ending in .drawing)
  .git/            its versions (hidden)
```

One sentence per line makes versions readable and lets two people change different
sentences of a paragraph without conflict.

## Drawings in a document

A drawing is a figure whose picture is a presentation of one slide, drawn with the
canvas of Stage.

- **Storage.** A drawing is a folder whose name ends in `.drawing`, such as
  `figures/drawing-1.drawing/`. It holds `presentation.toml`: one slide, no theme, the
  slide the size of the drawing (360 × 216 points at first, no side under 24). The
  figure names the folder as it would a picture: `![A pump](figures/pump.drawing)`.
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

## Windows on one session

A document is shown in more than one window: the pages in the main window, and each manager
(Notations, Bibliography) in a window of its own by default, or docked beside the pages as
a side panel. All of them are windows on the **same session of the same host**; nothing but
the session is shared.

**Attaching.** The main window opens the session (`Call::Open`) and names it to the others
in their address: `?panel=notations&session=3` (`ui/src/panels/panels.ts`: `panelAddress`,
`panelRequestOf`). A second window sends `Call::Follow { session }` (the same call decker
Talk's audience window uses; it replaced `SlidesFollow`) and is answered by `Reply::Followed`:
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
have a window (name, title, first size); `registry.ts` maps each to its component, the same
one docked and in its window (`ManagerFrame.svelte` puts the list on the left and the form on
the right from 640 px of width, and stacks them at side-panel width: a container query, one
component). `Panels` (`panels.svelte.ts`, one for each document window) answers the commands:
View > Notations opens the window, or brings it forward, where the person keeps the panel in a
window (the default), and shows or hides the docked panel where they docked it. The choice
and each window's size and place are kept per person in the storage of the web view
(`decker.panels`, `decker.panelFrames`), which all windows of an app share.
**To make another panel detachable** (Outline, Review, a macros output): add its line to
`DETACHABLE`, its component to `PANEL_COMPONENTS` (it takes `PanelProps`), and let the
Editor's command call `panels.show(id)`; no call, message, window or permission changes.

**In the app.** `write/src-tauri/src/panels.rs` makes, finds and closes the windows
(`open_panel`, `close_panel`, `close_panels_of`, `close_self`, `raise_self`), named
`panel-<panel>-<session>`; the capability `default.json` covers `main` and `panel-*`; when
the main window is destroyed so are they. `write/src/panelWindows.ts` is the front end's
side, and keeps the size and place of the window it runs in (Tauri's move and resize
events). Nothing needs a shell at build time.
**In a browser** the window is a second page (`window.open` with the size as features,
`BrowserPanelWindows`); the tests drive it (`write/e2e/managers.test.mjs`, the other
Write tests start with the managers docked, `harness.mjs`). Not detachable: Stage has no
manager, so it is left as it is.

## The bibliography manager

A person's `.bib` file is precious, so it is never rewritten whole. `decker-science`
(`bib/source.rs`) reads it as **pieces of text**: each entry as written, and the text
between entries (comments, `@string`, `@preamble`, blank lines) as written. An edit
replaces the pieces it concerns and nothing else; the text of the fields of a changed
entry that did not change is reused, and a new entry copies the line ending, the
indentation and the quotes or braces of the file. `bib/import.rs` adds the works of
BibTeX or CSL-JSON text and reports those already there (same DOI, same title, same key).

The session changes works with `OpenDocument::change_bibliography`
(`decker-session/src/open/bibliography.rs`): the file is written at once (atomically, by
`Folder::write_beside`), and the step of undo remembers what the file held before and
after (`FileEdit` in `history.rs`), so undo and redo write it back. A change that also
concerns the text is part of the same step: renaming a key runs
`Command::RenameCitations` (every citation of it, notes included), and a first work in a
document that names no bibliography makes `references.bib` and names it in the title
block. `works()` (`works.rs`) is the question the window asks: each work with its fields,
what it lacks for its type, and where it is cited (`Document::citation_uses`).

**Keywords.** `bib/keywords.rs` reads the `keywords` field (commas or semicolons, braces
protect a comma), folds a keyword for matching (`fold`: case and accents) and for
near-duplicates (`normal_form`: also hyphen/space and a plural `s`), counts them, and renames,
merges (a rename to a keyword that exists) or deletes one over a whole `BibSource`. Only
the works that have the keyword go through `BibSource::put`, so the others are not rewritten,
and a work keeps its own separator (a work with fewer than two keywords takes the file's).

**The master library.** The same mechanism serves the bibliography and the notations
(`session/src/master.rs`: `Master<T>`, `MasterKind`, `Presence`). The person names each master
file in `settings.toml` of the config folder (`bibliography_library`, `notations_library`),
the file is read once and again on Reload, a write is atomic and rewrites only what changed,
and an entry of the document is compared with its twin of the file (`Presence`: in the
document, differs). In the panels `parts/library/` holds the shared parts: the source switch
"This document / Library", the bar (choose, reload) and the clash notice. The rest of this
paragraph is about the bibliography; the notations follow below. The person's `.bib` is named in `settings.toml` of the config folder
(`decker_spell::config_folder`, or `DECKER_CONFIG_FOLDER`); `session/src/settings.rs` reads and
writes it keeping unknown keys. `session/src/library.rs` (`Library`) parses the file once into a
`BibSource`; the panel gets `LibraryView`, summaries and not entries (key, authors, year, title,
keywords, whether the document has the key, whether that work differs). The file is read when
the panel opens and on Reload, never watched. A change of the library (`LibraryChange`: rename
or delete a keyword, set the keywords of one work, send works of the document, choose the
file) reads the file again, changes the works concerned, and writes it beside itself and
renames it: one atomic write, outside every document's undo. Copying from the library into
the document is a `BibChange` (`FromLibrary`, `RemoveUncited`, `RenameKeyword`,
`DeleteKeyword`; `open/apply.rs`): the entry travels as its own text
(`BibSource::entry_text`, `put_text`), the same key with the same content is left, with other
content it is a clash that is reported and left unless the library's is taken, and the citation
of what was copied is put at the caret in the same step of undo.

The host has four calls for this, `Works`, `ChangeWorks`, `Library` and `ChangeLibrary`
(`decker-host/src/bibliography.rs`).
The panel is `apps/ui/src/parts/bibliography/`; its logic (search, sort, keys, forms by
entry type) is in `works.ts` and the typing-time logic of keywords (suggestions, filter) in
`keywords.ts`, with tests; the components only draw it. A long list is drawn in pages of
100 rows. Hayagriva `.yml`
files are listed by key for completion but not edited. Fetching a work by DOI or arXiv is
not done (it needs the network), and decker Stage has no manager. The panel is a manager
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
(`decker-session/src/open/notations.rs`), the same way as works: the file is written at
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
resolved (`Clash::Keep` / `Take`). `session/src/notation_library.rs` gives the panel
summaries only (name, kind, symbol, tags, in the document, differs); `open/notations.rs`
makes `FromLibrary`, `UpdateFromLibrary`, `AddMissing` and `KeepUsed` as one step of undo;
`Send` writes the master file outside the undo. The host calls are `NotationLibrary`,
`ChangeNotationLibrary` and the shared `ChooseLibrary` (`decker-host/src/library.rs`).
A release-only test holds 2,000 notations to a budget (`tests/library_budget.rs`).

The host has three calls, `Notations`, `ChangeNotations` and `ReadPreamble`. The panel is
`apps/ui/src/parts/notations/` (View > Notations, Insert > New notation; a window of its own
by default, see "Windows on one session"); its logic is in
`notations.ts` with tests. Left out: a typeset preview of the symbol (the form shows its
source), editing styles, the command line, and decker Stage
(its presentations have no manager).

## Python and `decker host`

`decker host` is the host over stdin and stdout (`decker-cli/src/host.rs`): one JSON frame
per line, the same frames as `decker serve` (both use `decker-host/src/frame.rs`), one host
per process. Scripts get calls the windows do not need, in `decker-host/src/scripting.rs`
(`Hello` with a schema fingerprint, `Batch`, steps, `Blocks`, `Settle`, Markdown, PNG,
`Measures`). The wire types also derive `schemars::JsonSchema`; `kit/python/decker/_wire/`
holds the schema and the Python types generated from it, and tests fail when they are
stale. The package `kit/python` is a thin client: it keeps no model of its own. See
[python](python.md).

**Macros** (`decker-host/src/macros/`) are Python files run by the host, not by the window. The window
sends `Call::RunMacro`; the host opens a step on the session, starts the person's Python on
`python -m decker._macro file` with a one-time token, and the script connects back over a loopback
socket (`decker.current()` then talks to that same session). Exit 0 ends the step as one undo
step; any other end rolls it back. The window only hears `Event::Macro` pushes (started, printed
lines, finished) and, while a macro runs, the host refuses the window's own edits to that session.
The window code is `kit/apps/ui/src/macros` and `parts/macros`.

## Assistants: `decker mcp`

A program that runs an assistant (the person's choice, with the model of its choice) starts
`decker mcp` and talks to it over standard input and output, in the Model Context Protocol
(MCP): JSON-RPC 2.0, a message to a line. The page for the person is [agents](agents.md). The crate
is `decker-mcp`; its `lib.rs` has a table of the modules.

**The tools are made for their reader.** They are twenty-three, not the hundred calls of a
window. An assistant has little room and asks once for all it wants: `edit_document` and
`edit_presentation` take a list of edits, made one after the other on a draft
(`edit::Draft` of `decker-doc` and `decker-slides`: a copy, with the operations that made
it), then as one step of undo named after the program ("Helper: Split slide 4"), or not at
all. An answer names things by the ids the other tools take, is cut at about four pages with
the place to go on from, and says what to do next. Blocks travel as the Markdown of
`document.md`, slides and elements as the fields of `presentation.toml`
(`decker_slides::format::fields`), so that there is no third way to write a document. The
schemas of the arguments are generated from the Rust types and their comments
(`schema.rs`). What is wrong with a call is said by the tool, in words the assistant can act
on, not by an error of the protocol.

**The tools are given the open document itself**, on the thread of its session
(`decker-host/src/inside.rs`): they are Rust beside the host, and what they do does not fit in
one call of `messages.rs`.

**Two forms of the protocol.** The revision of 2026-07-28 did away with the handshake: each
request says who sends it. Most programs still shake hands (2025-11-25, 2025-06-18). Both are served
(`protocol.rs`); a tool does not know which.

**Our own protocol layer.** The official Rust SDK (`rmcp`, Apache-2.0) was looked at and not
taken. It rests on an async runtime (tokio, futures, tracing and what they bring), where the
Kit has threads and channels everywhere; what we use of the protocol is three requests and one
question. That is `rpc.rs`, `protocol.rs` and `server.rs`, under 900 lines with their tests, nothing new
to build on Windows, and the official schema was used to check every kind of answer. If the server
ever needs resources, prompts or HTTP, look at the SDK again.

**On the open window.** Before it opens a file, `decker mcp` asks the running apps whether
they have it open (`decker-mcp/src/link`). If one has, the *call of the tool* goes there, not
the calls of the host it is made of: the tool runs in the app beside the session, with the
same code, so an edit is one step of undo in the window and travels to it as any other.

- *Finding each other.* Write and Stage open a **door** when they start: a Unix socket, or a
  named pipe on Windows (the crate `interprocess`), and a file that says where, in a folder only
  the person can enter (`$XDG_RUNTIME_DIR/decker/run`, else `run` beside the working folders).
  Several apps have a file each; `decker mcp` asks them all, every time, so that a document
  opened or closed meanwhile is found where it is. The file of an app that crashed is removed
  by whoever finds nobody there.
- *Who may come in.* Whoever can read that file: the person's own programs. Never a port. The
  first line must repeat a random word from the file, which matters on Windows, where the
  names of pipes can be listed.
- *One mechanism.* The frames and `pipes::Remote` are those between Stage and Talk;
  `Remote::call_while` lets a caller give up, which takes a question off the screen.
- *What the person sees* is kept by the host (`decker-host/src/assistants.rs`) and pushed whole
  as `Event::Assistant` each time it changes; `parts/assistants/AssistantBar.svelte` draws it. The
  answers are calls (`AnswerAssistant`, `StopAssistant`), which an assistant has no way to make:
  the door takes tools only.
- decker Talk only shows a presentation, and has no door. `decker serve --assistants` opens
  one, for the browser tests.

### Comments and proposed changes on slides

A presentation is reviewed as a document is: the same `Comment`, signed changes, the same
`Decision` (accept or reject), a panel with the same words (`parts/slides/SlideReview.svelte`).
One thing differs, on purpose: **where a change that waits is kept**. In a document the
words added and removed both stay in the text. Two states of a slide cannot lie one over
the other and be read, and every output, number and search would have to leave one out. So
the slides are always those agreed on, and `Presentation::review` holds beside them
(`decker-slides/src/review.rs`):

- `comments`, each about a slide, an element, or the whole;
- `proposals`, each about one slide: add, remove, move, or change. A change keeps the slide as
  it was and as it would be. What the person did since is told apart element by element
  (`merged`): it is kept, unless both changed the same element; the proposal then no longer
  applies and says so.

An assistant's edits with `propose` are made on a draft of the presentation *as proposed*
(`Presentation::as_proposed`), and what differs from the slides becomes the proposals
(`Editor::propose`): a second request builds on the first. The design and the title block cannot be
proposed. The file has `[[comments]]` and `[[proposals]]`, which name slides and elements by
their rank (`format/review.rs`). `Call::SlidesProposed` typesets a slide as it would be, for the
panel. No tool accepts or refuses.

### What an assistant must not be able to do

An assistant acts on what it reads, and what it reads may be written by someone else. Assume
its model has been talked into helping an attacker; then:

- **It must not run code.** No tool takes code. `run_macro` runs only a file that is already
  among the person's or the document's macros, after the person agreed to that file's very
  text (the yes is void when the text changes, and does not mark the document's macros as
  trusted). No tool writes a macro: an export must have the ending of its format and Typst's own
  sandbox keeps Typst code off the disk and the network.
- **It must not read or write elsewhere.** Every path is resolved, links followed, and
  compared with the folders the person gave (`access.rs`); outside, the person is asked about
  that one path. Inside a document, a name (a picture, a bibliography) cannot lead out of its
  folder (`Folder::inside`, Typst's `Files`).
- **It must not answer for the person.** Questions go to the person through the window or
  the program (`consent.rs`, `server.rs`), never through an argument. An answer comes back with a
  ticket that is random, good once, for fifteen minutes, and only for the call it was given
  to. It cannot accept its own proposals, nor undo the person's steps; restoring a version keeps the
  state before as a version.

What is left: the text of the document goes to the model, that is the point of it; a link the
person (or a repository they cloned) put inside a document's folder is followed, since
people link their figures; and a
document in the folders given can be spoilt, which undo and versions repair. A program that
runs an assistant usually has tools of its own (a shell, files): decker cannot limit those.

## Where to look

| To understand | Read |
|---|---|
| What a crate is for | The top of its `src/lib.rs` |
| A type or function | Its doc comment, or `cargo doc --open` |
| Why something is designed so | `docs/design/design.md` |
| What is built so far | [progress](progress.md) |
