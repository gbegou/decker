# Pictures made for the size they are shown at

A window never draws a photo or a plot far smaller than it is: it is given a smaller one. This page follows such a picture
from the file to the screen, in Write, Stage and Talk, and says why a PDF has the one of the file.

**Why.** The web view of Linux draws a picture smaller by taking one pixel here and there. The axis of a plot is a line
two pixels wide: at a third of its size it often falls between the pixels taken, and is not there. A smaller picture in
which each pixel is the mean of those it covers has a paler line, but has it.

## Who does what

| Step | Slides and the pages of a PDF | Pages of a document |
|---|---|---|
| 1. The window says a size | `pictureWidth` (`ui/src/slides/width.ts`): the width of the whole slide in pixels, 200, 400, 800… | `pictureScale` (same file): the pixels that a point takes, 1/2, 1, 2, 4… |
| 2. It is sent | `width` in each call that gives a picture | `scale` in `Call::Look`, once for all the pages |
| 3. The pictures are made | `for_width` in `decker-host/src/small_views.rs`, on the thread of the call | `ShownSize` in `decker-session/src/view.rs`, each time a page is sent |
| 4. Both use | `SmallPictures::shrunk` in `decker-typeset/src/small.rs` | the same |

**The size** is in pixels of the screen: a dense screen and a zoom ask for more. It goes up by doubling, so a picture has
at least the pixels of its view and less than twice as many, and a window made a little larger asks nothing new.

**`SmallPictures::shrunk`** takes the SVG of a page and gives the same SVG with each picture brought down to the size it
has there. The text and the drawings are left alone. A picture is never made larger, a photo stays a JPEG, and one under
64 pixels is not touched. What was made is kept (64 MB at most), since a page changes at every key and its pictures do not.

A call without a size, or a document before its first `Look`, gives the pictures whole. That is never wrong, only less
well drawn.

## In each app

- **Write.** A new `scale` has the pages with pictures sent again as they are looked at; the page before stays until then.
  The strips sent for a key are made for the same size.
- **Stage.** The session gives the page just changed whole, and it shows until the one for the size has come
  (`FittedPages`, `ui/src/slides/fittedPages.svelte.ts`): typing does not wait for pictures. The calls with a `width` are
  `SlidesPresent`, `SlidesLayers`, `SlidesFitted`, `SlidesOverview`, `CompareSlides`, `LayoutPictures` and `SlidesProposed`.
- **Talk.** Each screen asks for its own width (`parts/slides/Screen.svelte`), and what comes next is asked ahead
  (`ui/src/talk/presentationDeck.svelte.ts`, `pdfDeck.svelte.ts`). `PdfPage` has a `width` too.

These calls may be slow, and stand aside of the order of the others (`ui/src/backend/aside.ts`): a key never waits for them.

## What keeps the pictures of the folder

A PDF, a print (which is a PDF) and every export are typeset from the document and its files. They ask no window for
anything, and nothing above is on their way: small pictures exist only in the SVG sent to a window. Keep it so. Whoever
writes a file must not start from a page that a window has. `decker-host/tests/whole_pictures.rs` shows a small picture in
the window, exports, and reads the width of the picture in the PDF, for a document and for slides.

## A picture replaced on the disk

A plot is often drawn again by a script while the document is open.

1. Typesetting notes each file it reads, with its date (`FilesRead`, `decker-typeset/src/files_read.rs`, through
   `Files::noted_in`). A file that was asked for and is not there is noted too.
2. Twice a second the session looks whether someone changed its files. `look_at_pictures` compares the dates:
   `open/outside.rs` for a document, `slides/mod.rs` for slides.
3. When one differs, the pages are typeset again. A small picture is kept by a fingerprint of the whole one, so the old
   one is not taken for the new.

What another program changes in the text itself is another story: see [Files](files.md).

## Adding a view

1. Give the call that brings its picture a `width`, and pass the answer through `for_width`.
2. In the window, ask with `pictureWidth(shown)`, where `shown` is the width of the whole slide there, read in a `$derived`.
3. Keep what is shown until the new one has come, and drop an answer that is no longer wanted.
4. If making it can be slow, put the call in `ASIDE`.
