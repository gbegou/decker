// How wide a picture is asked for a small view.
//
// A picture far larger than its view is drawn badly by the web view of Linux: it takes one pixel
// here and there, and the thin lines of a plot fall between them. A thumbnail, or the next slide
// of a talk, therefore asks the host for a picture of its own size (`width` in the calls
// `SlidesPresent`, `SlidesLayers`, `SlidesThumbnail` and `PdfPage`; crates/decker-typeset/src/small.rs).

/** The narrowest picture asked. */
const NARROWEST = 200;

/**
 * The width to ask for a view `shown` pixels of the page wide, in pixels of the screen: the first
 * of 200, 400, 800... that is enough. In steps, so that a window being made larger does not ask
 * every picture again at each pixel; and never as much as twice the view, above which lines go.
 */
export function pictureWidth(shown: number, density = window.devicePixelRatio || 1): number {
  const steps = Math.ceil(Math.log2((shown * density) / NARROWEST));
  return NARROWEST * 2 ** Math.max(0, steps);
}
