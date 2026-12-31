// Pictures that come from outside decker: dropped on the canvas from the file manager,
// or pasted from the clipboard. They have no file decker can name (a browser never
// says where a dropped file is), so their bytes are sent to the session, which writes
// them into the presentation's folder (`AddPictureData`), and the picture is placed
// where it was dropped, at its own proportions.

import type { Point } from "../wire/Point";
import type { Rect } from "../wire/Rect";
import type { Size } from "../wire/Size";
import type { SlideSource } from "./source";

/** The endings of the names of pictures the typesetter reads. */
export const PICTURE_ENDINGS = ["png", "jpg", "jpeg", "gif", "webp", "svg", "pdf"];

/** The ending a kind of picture is written with, by its media type. */
const ENDING_OF_TYPE: Record<string, string> = {
  "image/png": "png",
  "image/jpeg": "jpg",
  "image/gif": "gif",
  "image/webp": "webp",
  "image/svg+xml": "svg",
  "application/pdf": "pdf",
};

/** How much of the slide a picture placed takes at most, across and down. */
const LARGEST = 0.5;

/** Whether a file is a picture decker can show: by its name, else by its media type. */
export function isPicture(name: string, type: string): boolean {
  const ending = name.includes(".") ? name.split(".").pop()!.toLowerCase() : "";
  return PICTURE_ENDINGS.includes(ending) || type in ENDING_OF_TYPE;
}

/**
 * The name to write a picture under: its own when it has an ending decker knows, else
 * one made from its media type (a pasted picture is called `pasted.png`).
 */
export function pictureName(name: string, type: string): string {
  const ending = name.includes(".") ? name.split(".").pop()!.toLowerCase() : "";
  if (PICTURE_ENDINGS.includes(ending)) return name;
  const stem = name === "" ? "pasted" : name;
  return `${stem}.${ENDING_OF_TYPE[type] ?? "png"}`;
}

/**
 * Where a picture goes: at most half the slide each way, at its own proportions (4:3
 * when they are not known), its middle at the point it was dropped,
 * kept on the slide.
 */
export function pictureRect(natural: Size | null, at: Point, slide: Size): Rect {
  const own = natural && natural.width > 0 && natural.height > 0 ? natural : { width: 4, height: 3 };
  // Never larger than the picture itself, in points: a small icon stays small.
  const fit = Math.min((slide.width * LARGEST) / own.width, (slide.height * LARGEST) / own.height, natural ? 1 : Infinity);
  const [width, height] = [own.width * fit, own.height * fit];
  const x = Math.min(Math.max(at.x - width / 2, 0), slide.width - width);
  const y = Math.min(Math.max(at.y - height / 2, 0), slide.height - height);
  return { x, y, width, height };
}

/** Bytes as base64, the way they travel in JSON. */
export function base64Of(bytes: Uint8Array): string {
  // Through a string of one character a byte, a piece at a time: `btoa` takes no bytes,
  // and a spread of millions of arguments would overflow the stack.
  let binary = "";
  const piece = 0x8000;
  for (let start = 0; start < bytes.length; start += piece) {
    binary += String.fromCharCode(...bytes.subarray(start, start + piece));
  }
  return btoa(binary);
}

/** The size of a picture in pixels, or `null` when the browser cannot read it (a PDF). */
async function sizeOf(blob: Blob): Promise<Size | null> {
  const address = URL.createObjectURL(blob);
  try {
    const image = new Image();
    image.src = address;
    await image.decode();
    return image.naturalWidth > 0 ? { width: image.naturalWidth, height: image.naturalHeight } : null;
  } catch {
    return null;
  } finally {
    URL.revokeObjectURL(address);
  }
}

/**
 * Makes a picture part of the presentation and puts it on the slide shown, its middle
 * at a point (`null`: where there is room for it). Gives whether it was placed: a source
 * that cannot take pictures as bytes places none.
 */
export async function placePicture(source: SlideSource, blob: Blob, name: string, at: Point | null): Promise<boolean> {
  if (!source.addPictureData || (source.slide === null && !source.design)) return false;
  const [bytes, size] = await Promise.all([blob.arrayBuffer(), sizeOf(blob)]);
  const path = await source.addPictureData(pictureName(name, blob.type), base64Of(new Uint8Array(bytes)));
  // Without a point, the program finds the place, and measures the picture itself.
  const rect = at && pictureRect(size, at, source.size);
  source.run({ type: "InsertElement", value: { what: { type: "Picture", value: { source: path } }, rect } });
  return true;
}
