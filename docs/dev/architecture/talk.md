# decker Talk

How a talk is presented: two windows that show the same moment, the pen, the PDF.

## Presenting with two windows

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
every slide of the edition presented, the talk unless another is chosen, see [editions](stage.md#editions-the-talk-the-handout-and-ones-own)). Numbers count those slides, so a slide in the handout only, or a draft, is skipped and has none there. The keys of a speaker have no modifier, so they are not shortcuts of the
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
now and the ink so far; see
[windows on one session](apps.md#windows-on-one-session)), then shows each
`Presenting` pushed, asking the page of the moment as the presenter's does
(`ui/src/talk/following.svelte.ts`). It never closes the session.

**The keys work in both windows.** The system gives the keyboard to one window, and a speaker looks at the slides. The
audience's window passes each key to the session (`Tell` with `WindowRequest::TalkKey`), and the presenter's presses it
as its own (`talk/src/passedKeys.ts`): so it works in the app, in a browser and for a presentation that Stage holds. The
Rust side gives the presenter's window the keyboard after the other is shown or moved, and closes the audience's when the
presenter's is gone (`window_event` in `decker/src/apps/talk.rs`).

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
([builds](stage.md#builds-a-slide-click-by-click), "Playing a click"); going back, or jumping, shows at once, and so does everything
when the system is asked for less motion.

Videos play over their place, those inside a group too (`videosAt` places them by the
group's box and rotation). In the app they play from their file through Tauri's asset
protocol. In a browser `decker serve` gives them on the port of its web socket:
`GET /media/<session>/<path>` (`decker-cli/src/media.rs`) answers only with a file
inside the folder of a presentation open under that number
(`Host::presentation_file`: the path is followed to where it really is, links and
`..` included, and must still be inside the folder), refuses a request a page of
another site makes, and gives parts of a file (`Range`) so a video can be played from
its middle.

**Pictures that come late.** A screen shows the slide before until the picture of the new one has come
(`parts/slides/Screen.svelte`). It asks by the slide, the click and the width, never by the moment as an object: the
audience's window gets a new one with each move of the laser. In the desktop app the pictures do not come in the order
they were asked, so one older than what is shown is dropped. `talk/e2e/late.test.mjs` holds the answers back to check both.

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
saved: it belongs to the talk, and goes with the session. A small
toolbar of the tools shows over the slide while the mouse moves, and hides when it rests.
Colors and widths: six pens, four highlighters, three widths.

The notes are shown with their styles; a formula in them is shown as written, not typeset
(typesetting notes would need a page of their own from the session for each slide).

**Presenting a PDF.** The host opens a PDF as a session of its own kind
(`OpenedKind::Pdf`, `decker-host/src/talk.rs`), and gives each page as an SVG picture
(`PdfPage`, `decker-typeset/src/pdf_pages.rs`; each view asks pictures of its own size, see "Each view has
pictures of its own size" in [stage.md](stage.md)), like the pages of slides: the windows show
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
  note (`decker-session/src/pdf_notes.rs`).
- **Beamer's notes on a second screen** (`show notes on second screen=right`): a page
  much wider than a slide (more than 2.3 times as wide as high) is cut in two; the
  audience sees the left half, the presenter reads the right half as the notes (a
  picture), and the button "Notes on the right half" switches it by hand.

**Screens.** In the app the presenter's window asks the screens (`screens`, in
`kit/crates/decker/src/apps/talk.rs`) and `chooseLayout` (`ui/src/talk/screens.ts`, tested) puts
the presenter on the main screen and the audience full screen on the largest other one.
S swaps them, and the choice is remembered for that set of screens (their names and
sizes), so the projector of a room is found again. With **one screen** the window shows
what the audience sees, full screen, the pen still in hand; V shows the presenter's view.
Nothing of the talk is drawn before the screens are known: the audience must not see the
notes for an instant while the talk opens. In a browser the screens are not known: the
audience's window is a tab. `?screens=1` in the address says there is one, for the tests.

**Rehearsal.** "Rehearse" counts the time spent on each slide (`ui/src/talk/rehearsal.ts`)
and keeps it for that file (in the window's storage); at the next talk the bar says how
far ahead or behind the rehearsal the talk is on reaching each slide.

**Presenting from decker Stage.** F5 presents from the first slide, Shift+F5 from the
slide shown, with Talk, on the presentation as Stage has it, unsaved changes included,
and an edit made in Stage during the talk shows at once. Talk does not open the file: it
works on **Stage's own session**.

- In the app Stage starts its own program again as decker Talk
  (`kit/crates/decker/src/apps/present.rs`; on a Mac through `decker Talk.app` when it is beside
  `decker Stage.app`): `decker talk --follow 3 --from 12`, with its standard input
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
