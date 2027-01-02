// How wide a picture is asked for a view.
//
// A picture far larger than its view is drawn badly by the web view of Linux: it takes one pixel
// here and there, and the thin lines of a plot fall between them. Every view of a slide (the
// canvas, the slide of a talk, a thumbnail) therefore asks the host for a picture of its own size
// (`width` in the calls; crates/decker-typeset/src/small.rs). The pages of decker Write, which are
// not all of one width, say how large a point of them is (`scale`).

import { devicePixelRatio } from "svelte/reactivity/window";

/** The narrowest picture asked. */
const NARROWEST = 200;

/**
 * The width to ask for a view `shown` pixels of the page wide, in pixels of the screen: the first
 * of 200, 400, 800... that is enough. In steps, so that a window being made larger does not ask
 * every picture again at each pixel. Never less than the view has, or the picture would be
 * blurred; and never as much as twice, above which lines go.
 *
 * `density` is how many pixels the screen has for one of the page. Read in a `$derived`, it is
 * followed: a window taken to a sharper screen asks sharper pictures.
 */
export function pictureWidth(shown: number, density = devicePixelRatio.current ?? 1): number {
  const steps = Math.ceil(Math.log2((shown * density) / NARROWEST));
  return NARROWEST * 2 ** Math.max(0, steps);
}

/**
 * How many pixels of the screen to make the pictures of a page for, for each point of it, when a point
 * takes `shown` pixels of the window: the first of 1, 2, 4... (or a half, a quarter...) that is enough, for
 * the reasons `pictureWidth` gives.
 */
export function pictureScale(shown: number, density = devicePixelRatio.current ?? 1): number {
  return 2 ** Math.ceil(Math.log2(shown * density));
}
