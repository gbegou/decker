// The pictures of a slide with builds, as a window holds them: the layers the session
// typeset (`SlidesLayers`), each picture given an address the page can draw from.
//
// A layer is what does not change (one picture of the whole slide, at rest), or one
// element, whose pictures are put at its appearance by the window (`slides/timeline.ts`).

import type { ElementId } from "../wire/ElementId";
import type { SlideId } from "../wire/SlideId";
import type { SlideLayers } from "../wire/SlideLayers";

/** A picture of a layer, shown from a click until the next one's. */
export interface HeldPicture {
  from: number;
  /** The size of what it shows, in points, without the margin around it. */
  width: number;
  height: number;
  /** The address the page draws it from. */
  address: string;
}

/** A layer, its pictures ready to be drawn. */
export interface HeldLayer {
  /** The element it shows; `null` for a picture of the whole slide. */
  element: ElementId | null;
  /** The room around the element in its pictures, in points. */
  margin: number;
  pictures: HeldPicture[];
}

/** The layers of a slide, back to front. */
export interface HeldLayers {
  slide: SlideId;
  layers: HeldLayer[];
}

/** The rank of the picture a layer shows at a click: the last that started, else the first. */
export function pictureAt(pictures: readonly { from: number }[], click: number): number {
  const started = pictures.filter((picture) => picture.from <= click).length;
  return Math.max(0, started - 1);
}

/** Gives the pictures of the layers their addresses. They are given back with `release`. */
export function hold(layers: SlideLayers): HeldLayers {
  return {
    slide: layers.slide,
    layers: layers.layers.map((layer) => ({
      element: layer.element,
      margin: layer.margin,
      pictures: layer.pictures.map((picture) => ({
        from: picture.from,
        width: picture.size.width,
        height: picture.size.height,
        address: URL.createObjectURL(new Blob([picture.svg], { type: "image/svg+xml" })),
      })),
    })),
  };
}

/** Gives the addresses back once the slide is no longer shown. */
export function release(held: HeldLayers): void {
  held.layers.forEach((layer) => layer.pictures.forEach((picture) => URL.revokeObjectURL(picture.address)));
}

/** Waits until every picture can be drawn, so that a slide never shows with a piece missing. */
export async function drawable(held: HeldLayers): Promise<void> {
  const loaded = held.layers.flatMap((layer) => layer.pictures).map((picture) => {
    const image = new Image();
    image.src = picture.address;
    // One that cannot be drawn is left as it is: the others still show.
    return image.decode().catch(() => undefined);
  });
  await Promise.all(loaded);
}
