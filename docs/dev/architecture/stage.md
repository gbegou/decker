# Slides

How decker Stage edits, how a slide becomes a page, and what builds are.

## The canvas

decker Stage (`kit/apps/stage/`) has a start screen (new, open, recent, import of a
.pptx) and the window of a presentation: the sorter on the left (a right click on a thumbnail, or its "⋯" button, opens the
slide's menu, `SlideMenu.svelte`: duplicate, draft, delete, new slide, where it is shown,
and a new slide after it with each layout), the canvas with the
notes under it, the inspector and the problems on the right, the source of
`presentation.toml` beside the canvas when asked. Its commands are in
`stage/src/commands.ts`, its menus in `stage/src/menus.ts`, as in Write.

The canvas (`parts/slides/Canvas.svelte`) shows the page of the slide as a picture and
draws over it, in an SVG in slide points (`Overlay.svelte`), what the frames of the
session say: an invisible box a top-level element to hit, the selection with its eight
handles and its knob to rotate, the ghosts of a drag and the guides it snaps to. It knows
nothing of the app: it takes a `SlideSource` (`slides/source.ts`), which
`OpenPresentation` is, both for Stage and for a drawing in Write (see
[drawings in a document](files.md#drawings-in-a-document)).

A comment has a mark on the canvas (`CommentMarks.svelte`, `commentMarks` in `slides/review.ts`): at the top right corner of the
element it is about, or beside the slide when it is about the slide or its element is gone. Several on one element share a mark, resolved
ones have none. A click opens the panel at the comment. The marks are buttons over the picture of the page, so they are
never printed or presented.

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
dropped files (`dragDropEnabled: false`) so that the page receives them (on Linux the web view
hides them, and `decker/src/dropped.rs` gives them to the page), and its
backend reads a pasted picture through the clipboard plugin. A `SlideSource` without
`addPictureData` takes no dropped pictures.

**Inserting and arranging.** Stage's Insert menu (`stage/src/insertCommands.ts`) has a
command for every kind of element, each sent as `InsertElement` with a `NewElement`;
what the element holds and where it goes is decided once, in
`decker-slides/src/edit/insert.rs`, so a script inserts the same. The kinds are those of
`ElementKind`: text box, picture, video (or animated GIF), shape, table, displayed
formula, Typst element, outline, **references** (the list of the entries cited, printed
where the element is: the first one of the presentation takes Typst's one
`bibliography`, title left out; `slides.references` in the template), **symbols** (the notations that the
formulas of the slides use, by group: `shown_notations` in `decker-slides/src/notations.rs`, drawn by
`notation-nomenclature` with their names; a table in PowerPoint, `pptx/notations.rs`), and group.
Ready-made outlines (triangle, diamond, pentagon, hexagon, star, callout, block arrow)
are `NewElement::Polygon`: a closed `ShapeKind::Path` from `Polygon::path`, edited as any
path. The Typst element starts from a short working example (`ui/src/slides/starters.ts`:
a CeTZ drawing, a cetz-plot plot, a listing of code), and its panel shows the markup in a
box of code (the field kind `code`). Slides made for a purpose (`AddPresetSlide` with a
`NewSlide`: an outline, a section, the references; `edit/preset.rs`) are ordinary slides of
a layout whose title says their purpose and whose body is the outline or the references.
The slide number, the date and a footer (`AddField`, `edit/fields.rs`) are text boxes
of the slide's **layout** holding `{{slide}} / {{slides}}`, `{{date}}`,
`{{presentation}}`: variables are filled in the texts of layouts and themes only (a
slide's own texts are printed as typed, so that the places of their letters stay those
of the model), hence a field goes to the layout, as PowerPoint's header and footer go to
the master. While a layout is edited, its panel lists the variables (`Variables.svelte`);
a click puts one on it. Variables can be joined: `{{section, " | ", subsection}}`
(`variables.rs`).

A chart is a Typst element too: three lists at the top of its source (the names of the series, their colors, the numbers) and the
drawing under them. The table of the panel (`parts/slides/ChartTable.svelte`) shows the lists of a source of that form, whoever wrote
it, and writes them back; the rest of the source is kept letter for letter, except that a series more or less changes the calls that
draw it (`ui/src/slides/chart.ts`). Every Typst element can name the colors of the theme: `theme.accent` (`typst` of
`decker-typeset/src/slides/kinds.rs`).

The Arrange menu (`stage/src/arrangeCommands.ts`) orders (front, forward, backward,
back), groups, aligns and spreads either by the selection or, with **Align to slide**,
by the slide (`AlignToSlide`, `DistributeOnSlide`), rotates by quarters, flips, gives the
style of one element to others (`PasteStyle`, `edit/painter.rs`: fill, outline, text
alignment, size and font, a formula's size and color), locks and hides
(`ElementAttrs::locked`, `hidden`; a locked element is skipped by every command that
moves or rotates, so neither a drag nor a nudge nor an align moves it, only its panel; a
hidden one is left out of the pages and of the frames). "Repeat" (Mod+Y) runs the last
insert or arrangement again. The inspector lists the slide's elements front to back
(`Layers.svelte`) with ↑ ↓, lock and hide. The View menu turns snapping off and shows a
grid of 20-point squares that drags snap to (`slides/snap.ts`, `Snapping`).

**Tools over the slide.** A tool that takes the mouse is not another case in
`Canvas.svelte`: it is a layer the canvas draws over the slide (`over`) and knows nothing
of. Paths are the first one (`PathLayer.svelte`, its maths in `slides/paths.ts`): a line
drawn by hand, a curve point by point, the points of a path edited. It works in points of
the slide; `DrawPath` and `SetPath` (`edit/path.rs`) fit the box around the curve and keep
the points in fractions of it. A rotated element rotates about the center of its box, so a box
that changes must move for the rest to stay in place: `Rect::replaced` works it out, for
paths and for crops (`CropPicture`, `edit/crop.rs`). A crop is kept in points of the
picture's natural size, which the session has Typst measure (`Call::SlidesPictureSize`),
and is shown in percent.

The right button selects what is under it and opens the menu of what is selected
(`CanvasMenu.svelte`; the lists are in `stage/src/canvasMenu.ts`); in a text being typed it
is the menu of the word, with the rows and columns when the text is a cell's. A command on a
table leaves the caret in its cell, or the nearest left (`caret_in`, `edit/tables.rs`), so
that its panel (`CellPanel.svelte`) goes on being about the same place.

**Layouts and themes are edited on the same canvas.** **Slide, Edit layouts and
themes** selects a layout (or a theme) with nothing of it chosen:
`Selection::Elements` whose container is `Container::Layout` or `Container::Theme`.
Everything follows from that selection. The session sends the frames of that layout's
elements (`decker_typeset::slides::design_frames`) in `SlideShown`, and, in each
`SlideDelta` while it is edited, its page (`SlideDelta::design`): a presentation of one
empty slide that uses it, typeset apart (`SlideView::design_page`), so the slides' own
pages are not touched. The window's `SlideSource.design` names the layout shown;
`Canvas.svelte` builds its selections in that container instead of a slide's, so a
click, a rubber band, a drag, a nudge, an insert, a paste or a drop act on the
layout's elements with the same commands. The strip on the left lists the themes and
layouts, each by its picture (`DesignSorter.svelte`); with nothing chosen, the inspector shows the font,
size, colors and background of the layout or theme (`DesignPanel.svelte`, which
sends the fields that differ, `ChangeFields`, as the panel of an element does: two changes made before the first is
answered do not undo each other; see `slides/changes.ts` and `edit/patch.rs`). Until the answer comes, the window lays
these fields over the presentation it holds (`slides/sentChanges.ts`), so that going back to the old value is a change too.
It does the same for what the other panels compare or send whole: a slide's own fields, the options of paragraphs, a table's
column, a build, a reveal, the title block. A color field (`ColorField.svelte`) offers the colors of the theme
where the person works first: `OpenPresentation.colors` gives them, by [their roles](themes.md#colors-by-role). The same command again goes back to the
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
draws them in a group rotated with the box (`rotate(angle cx cy)` about the center of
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

## The session of a presentation

A folder with a `presentation.toml` (or that file) opens a presentation. Its session
is in `decker-session/src/slides/` and is built like the document's, from the same
parts wherever they are not about documents:

| Shared with documents | Its own |
|---|---|
| `folder.rs` and `recovery.rs`: saving without half a file, the recovery copy, pictures taken into the folder, the dates of the files | the file is `presentation.toml`, read and written by `decker_slides::format` |
| `companions.rs`: the notations and the bibliography | the selection is `decker_slides::edit::Selection` (slides, elements, or text) |
| the clock, the pause that ends a run of typing, `Outside` | undo and redo of the presentation's transactions (`slides/history.rs`) |
| the shape of the thread: requests, showing what changed when the queue is empty, recovery now and then; when the whole is typeset (`typesetting.rs`) | `slides/view.rs`: pages reported **by slide**; `slides/whole.rs`: the whole, on another thread |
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
  `text` says where to draw the caret and the selection; a rotated element's caret is
  given unrotated, with its frame's rotation to rotate it by. A click on a rotated box is
  rotated back by its frame (`Frame::unrotate`) before it is looked up. Letters typed and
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

## From a presentation to its pages

A presentation takes the same road, through `decker-typeset/src/slides/`, with the
same words (`write`, `Written`, `typeset`, `Typeset`, `Options`):

1. `slides::write`: one page a slide, or one a click (`Pages::Slides` for the canvas
   and handouts, `Pages::Clicks` to present from: `Appearance::at(click)` of
   `decker-slides` says what each element looks like then). Each element is
   `slides.element(x:, y:, width:, height:, rotation:, [what it is])`; a group's
   elements are placed inside its box. The layout's elements (the theme's footer)
   come first, their `{{slide}}`, `{{section}}`… filled in (`variables.rs`; numbers
   count the slides of the talk, see "Editions" below). The presentation it is given has only the slides
   to write. The style of a text box comes from its paragraph, then its placeholder, then the layout and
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
   (`slides.own`, label `decker-e-<id>`); the reading takes the rotation away at that box,
   so the places of a rotated element are given in its own directions.
7. SVG and PDF come from `Compiled`, as for a document. `decker typeset` and
   `decker check` tell a presentation by the `presentation.toml` in the folder.

## Builds: a slide click by click

**The model.** A slide is a sequence of clicks, 0 to N; click 0 is the slide as it comes
in, and N is the highest click of its elements' builds (`Slide::last_step`). Every build
is a `Step` of an element (`decker-slides/src/animation.rs`): at a click it sets some of
the element's appearance (place and size, rotation, opacity, fill, color of its text) and says
how it gets there: its duration, delay and easing, whether it starts with the step
before or after it (`Trigger`), and its rank among the steps of its click (`order`).
How an element looks at click n is `Appearance::at(n)`: its own rectangle and rotation, with every
step up to n made in order. So the usual effects are all steps:

| Effect | Steps |
|---|---|
| Appear at click n | opacity 0 at click 0, opacity 1 at n |
| Disappear at n | opacity 0 at n |
| Emphasis (`color_at`) | fill or text color (or opacity) at n, and back at a later click if wanted |
| Move, grow, rotate | rectangle or rotation at n, played from the appearance at n−1 |

There is no separate "effect" type to keep in step with these: a PowerPoint fly-in is a
step whose rectangle starts off the slide; the PowerPoint export and import map steps to
and from entrance, exit, motion path, grow, spin and color effects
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
alone, unrotated, on a picture of its size with a margin around it, one picture for each
*state* (its size, its colors, the parts revealed: what cannot be had by moving a
picture); and the notes at the foot, one picture for each set of them. A slide without
builds stays one picture (`SlidesPresent`).

**Each view has pictures of its own size.** The web view of Linux draws a photo or a plot far smaller than it is by
leaving pixels out, and the thin lines of a plot go with them. A view therefore says how wide it is when it asks a slide
(`width` in `SlidesPresent`, `SlidesLayers`, `SlidesFitted`, `SlidesOverview`, `CompareSlides`, `LayoutPictures`,
`SlidesProposed` and `PdfPage`): the host gives the same SVG with each picture in it brought down to the size it is shown
at (`decker-typeset/src/small.rs`, called from `decker-host/src/small_views.rs`, off the thread of the session). A
picture is never made larger, and a photo stays a JPEG.

- The width is in pixels of the screen, so a dense screen asks more, and so does the canvas once zoomed in
  (`ui/src/slides/width.ts`). It goes up in steps, each twice the one before: a picture has at least the pixels of its
  view and less than twice as many, and a window that is made a little larger asks nothing new.
- In Stage, the session gives the page just changed whole, and it shows until the one for the size has come
  (`ui/src/slides/fittedPages.svelte.ts`): typing does not wait for pictures.
- In Talk, the next slide and the next clicks are asked ahead, at the width of each screen that will show them
  (`ui/src/talk/presentationDeck.svelte.ts`, `pdfDeck.svelte.ts`).
- The calls that make pictures may be slow, and stand aside of the order of the other calls of a window
  (`ui/src/backend/aside.ts`).
- The pages of decker Write get theirs in another way: see [Pictures on the pages](typing.md#pictures-on-the-pages).

**A new shape is seen on its slide.** It has the accent of the theme, unless that is lost on the background (less than 2
to 1): then the accent made lighter or darker, still a color of the theme (`Look::accent_shown` in
`decker-slides/src/look.rs`).

What happens is worked out once, in the shared front end (`ui/src/slides/timeline.ts`):
`playsOf` gives the changes of a click with their start and length (the steps in their
order; the first on the click, one "with" the step before starting with it, one "after"
when it ends, each then waiting its delay), and `playingOf` how each element looks sixty
times a second: its place, turn and opacity, and how far one picture has faded into the
next. `parts/slides/LayeredSlide.svelte` puts each picture at the appearance of the click and
gives the instants to the browser (Web Animations), which only joins them. The page always
describes the end of the click: when an animation ends, or is cancelled by the next click,
what is left is right. `Screen.svelte` shows a slide this way for decker Talk's windows,
Stage's present mode and the preview of the timeline, so a build plays the same everywhere;
`SlideVideos.svelte` moves a video with its picture.

**The canvas at a click.** Under the canvas of a slide with builds, a bar goes from **All**
to each click (`SlideCanvas.svelte`). At a click the canvas draws the layers and takes the
elements where they are then (`slides/clickView.ts`, a `SlideSource` over the
presentation's own); a drag is sent as `PlaceAt { click, rects }` and a rotation as `RotateAt`,
which change the element's build at that click, or add one. Typing leaves the click.

A PDF has no time: the talk's PDF is one page a click, the handout one page a slide at its
last click. PowerPoint has the reveal by paragraph as its own; a table or a drawing revealed
part by part comes whole there, and is reported. A resized box with words fades from the
words at one size to the words at the other: they are set again, not stretched.

## Editions: the talk, the handout, and one's own

[Editions](editions.md) has the model, which is that of documents; what is only for slides is in
`decker-slides/src/editions.rs`. `decker_slides::Output` names the two that are always there, the **talk** and the **handout**.

**An edition of one's own** is in the title block (`[editions.short]`, read by the code that reads those of a document).
`Presentation::printed` (`decker-slides/src/printed.rs`) gives the slides of an edition alone, without their tags, in a
`Printed<Presentation>`, and every exporter takes this and nothing else: nothing of a slide left out can reach a file, its speaker notes included
([Where content leaves decker](ways-out.md) lists the exports, and `decker-host/tests/ways_out.rs` looks for them in each). An outline
does not name a section whose slides are all left out. Its slides are numbered 1, 2, 3. The talk and
the handout are made the same way, but their slides keep the numbers they have among all
(`Presentation::kept_numbers`), because the numbers of one follow from the slides of the other.

A window presents an edition with `Call::SlidesPresentEdition`: the session then gives its pages (`SlidesPresent`,
`SlidesLayers`), and the host tells every window (`WindowRequest::PresentsEdition`), so that decker Talk's
audience window asks for them again. An edition of one's own prints the values of its own file, if it names one, in every
file and when it is presented (`Companions::values_for`).
Two people's versions of a presentation are not merged slide by slide, so there is no choice of tags to receive.

**A slide has one number, that of the talk** (`Settings::slide_numbers`, `slide_label` in `editions.rs`). The
handout prints it too. A slide that is only in the handout has a number between two others, "12.1"; one that is only
in the talk leaves a gap on paper; `{{slides}}` counts the slides of the talk. With `slide_numbers = "each"`, the talk
and the handout count their own slides, and a slide can have two numbers. In both, the editor (the canvas, the
thumbnails) shows a slide's talk number when it is in the talk, else its handout number, in the footer and in the mark
"H 12.1" of its thumbnail; a draft shows none. When the two differ, the
status bar says both. Windows work out none of this: `Reply::SlidesModel` sends the presentation with `shown`, which has
the slides of each edition and the numbers of each slide (`Presentation::shown`).

**How it is typeset.** The typesetter writes the slides it is given, and does not know of editions. There are two
compiles of the whole, each kept as long as it is worth it (`decker-session/src/slides/view.rs`):

| Pages | Edition | Kept | Used by |
|---|---|---|---|
| one a slide | none (all) | until the next change | the canvas, the thumbnails, a PDF of every slide, a page each |
| one a click | the talk | until the next change, made when first asked | a PDF of the talk, a page a click |
| any other | the edition asked | not kept: made at each export | every other PDF |

**One slide is typeset alone wherever that is enough** (`Options::only`): what is seen of a talk
is one slide at a time, and typesetting two hundred to change one would make each key wait. The
numbers of a slide are worked out by decker and written as they are, so its page is the same
alone as among the others, to the pixel (tested in `slides/alone.rs`). So:

- a change shows the slide edited, alone, at once (`SlideView::show_alone`); the others (a count in
  their footers) and the diagnostics follow 250 ms after the last key, typeset on another thread
  (`slides/whole.rs`, as for [a long document](typing.md#a-long-document-in-two-steps));
- opening a presentation shows its first slide, then the others;
- present mode and decker Talk ask for the slide they show, its clicks or its layers.

`stands_alone` says when it cannot be: a slide that cites an entry, uses an acronym or has Typst markup
that counts, whose page depends on the slides before it. Nothing then shows a change until the
whole does, but the session goes on answering. A presentation of ten slides at most is typeset whole
at every change.

Each PDF is then the whole of its compile; an edition with no slide gives no PDF but a
sentence that says why. `SlidesPages` says what a page is: a slide, a click, several slides on a sheet of A4
(`Sheets`), or a slide with its speaker notes under it (`decker-typeset/src/slides/notes_page.rs`). It says nothing of which slides:
that is the edition. In Stage, **Export as PDF…** asks both (see [PDF](pdf.md)); the terminal has `decker typeset talk --edition short
--per-click` (or `--with-notes`, `--per-page 4`; `--notes` also writes the file of notes
Talk reads beside a PDF). The same slides are written as pictures or as a Typst project
(`decker export talk --to svg|png|typst`, `decker-session/src/slides/outputs.rs`). The window asks for a PDF with
`Call::SlidesExportPdf { pages, choices }`, whose choices have the edition.

**In Stage**, the slide's panel, its menu in the strip and the **Slide** menu have one choice, **Show in** (`only` in the file and in the code): Talk, Handout and
Draft ready made, then the tags of one's own. Nothing chosen is everywhere, and a draft takes the other tags away (`toggled`,
`ui/src/document/editions.svelte.ts`, which Write uses too). A thumbnail has a mark for the tags of its slide (T, H or D, then
those of one's own), and a draft is drawn pale. **View, Edition…** (`OpenPresentation.edition`) draws the slides it leaves out pale, and presenting from Stage
presents it.

**PowerPoint** has one switch, a hidden slide (`show="0"`), skipped when presenting and
printed by default. Anybody can show it, so the export writes the slides of the talk alone; only *Every slide*
(`--edition all`) writes the others, hidden. The import reads a hidden slide as in the handout only. So a round trip needs *Every
slide*, a draft comes back in the handout only, and a slide in the talk only comes back everywhere.

**A drawing** in Write is a presentation of one slide: it is typeset with no output, so
its tags never matter, and nothing in Write offers it.

## Slides and layouts from another presentation

Slides do not stand alone: they name pictures, entries, notations, layouts and themes, and are
drawn for one size of slide. Three layers bring them over, each with what it knows:

1. **The model** (`decker-slides/src/reuse.rs`): a `Brought` is slides with the layouts and
   themes they use, or a whole design with no slide. It says what it needs (`Needs`: files,
   entries, acronyms, formula sources), takes other names for them, and fits itself to another
   size of slide. The commands (`edit/reuse.rs`) match layouts and themes by name. With *our*
   formatting, a layout we lack comes as it is, in its own theme, and the person is told (`Brought::unmatched`): in our
   theme, the slide's colors would mean something else; with *theirs*, one already here unchanged is used
   again and one whose name is taken is numbered ("Content 2").
2. **The session** (`decker-session/src/slides/{reuse,carry}.rs`) copies what is needed into the
   folder. Nothing there is replaced: a file whose name is taken gets a number, an entry whose key
   is another work's gets a new key, and the slides follow. A notation is one meaning in a whole
   talk, so ours stays and the person is told (`Carried`). A name that leads out of the other
   folder is not followed: a talk received from someone could otherwise take a file of the
   computer along. Undo takes the slides away; the files copied and entries added stay, as a
   picture taken in does.
3. **The host** (`decker-host/src/reuse.rs`) reads the other presentation for the time of a call,
   from a private copy, so it may be open elsewhere; a PowerPoint file is imported to one.

A **file of layouts** (`.dkl`, `Kind::Layouts` of `decker-container`) is a presentation without
slides, packed as the other files are. Everything above serves it unchanged, and any presentation
can stand in for one. Opened directly, it
starts a new presentation with these layouts (`createFrom` in `apps/stage/src/App.svelte`).

**A layout is chosen by its picture** in the strip above, in the panel of a slide (`LayoutChoice.svelte`) and for a new slide
(`SlideMenu.svelte`). The pictures are pages of sample slides, one for each layout and theme, with words in the places
(`decker-slides/src/sample.rs`). The window asks for them when such a list shows (`Call::LayoutPictures`,
`ui/src/slides/layoutPictures.svelte.ts`), and again only when a layout, a theme or a setting changed. They are typeset on
the thread of the call (`decker-session/src/slides/samples.rs`), so no key waits for them.

A theme can be the layout of a slide, and then looks like "Title and content": **Layout** offers it only to a slide that
has it, or when no layout belongs to it (`layoutChoices` in `ui/src/slides/model.ts`).

**A layout says only what differs from its theme** (`Layout::concise`): the starting ones, and those added to a theme, whose
columns share the place of its text (`Layout::preset_of`). Its panel shows what the theme gives where the layout says
nothing, and makes its own only the field that is changed (`changedFrom` in `ui/src/slides/placeholders.ts`). A layout whose
theme is deleted, or loses a placeholder, keeps what it had from it (`Layout::leaving`).

While a layout is edited, the places of its slides are outlined on the canvas
(`ui/src/slides/placeholders.ts`) and set in the panel. Moving one moves the boxes of the slides too.

**A box follows its layout until it is moved by hand** (`decker-slides/src/edit/follow.rs`). Each box has a rectangle of
its own in the file, and nothing says there whether a person chose it: a box was moved when it is not where its layout puts
it. So a change of a layout, a theme, the design, or the layout of a slide compares the places before and after, and moves
the boxes that were at the old ones, in the same transaction: one undo takes back both. A picture or a table put in place of
the text follows too. A box that a build moves about stays. Giving a slide the layout it has puts every box back
(**Reset to layout**).
