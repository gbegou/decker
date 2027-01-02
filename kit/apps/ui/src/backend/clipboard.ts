// The clipboard of a web page, in the forms decker reads: text, HTML and a picture. What
// the apps and the browser backend share, so that none of them writes it twice.

import type { ClipboardContents } from "./backend";

/** The kinds of pictures that are pasted: the ones the typesetter reads. */
const PICTURE = /^image\/(png|jpeg|gif|webp)$/;

/**
 * Reads the items of the page's clipboard (`navigator.clipboard.read()`) as text, HTML
 * and the first picture. A part that is not there is empty.
 */
export async function contentsOf(items: readonly ClipboardItem[]): Promise<ClipboardContents> {
  const contents: ClipboardContents = { text: "", html: "", picture: null };
  for (const item of items) {
    if (item.types.includes("text/plain") && contents.text === "") {
      contents.text = await (await item.getType("text/plain")).text();
    }
    if (item.types.includes("text/html") && contents.html === "") {
      contents.html = await (await item.getType("text/html")).text();
    }
    const kind = item.types.find((type) => PICTURE.test(type));
    if (kind && contents.picture === null) contents.picture = await item.getType(kind);
  }
  return contents;
}

/** How many times the clipboard is read when something else is copied meanwhile. */
const TRIES = 3;

/**
 * What the clipboard holds now. Something copied between the list of its items and their content makes the browser
 * refuse the content ("Clipboard data has changed"): the clipboard is read again then. `null` when it cannot be read.
 */
export async function contentsNow(read: () => Promise<readonly ClipboardItem[]>): Promise<ClipboardContents | null> {
  for (let tried = 0; tried < TRIES; tried += 1) {
    const items = await read().catch(() => null);
    if (!items) return null;
    const contents = await contentsOf(items).catch(() => null);
    if (contents) return contents;
  }
  return null;
}

/**
 * Puts a text and its HTML on the clipboard of the page in one go: a program that reads
 * HTML takes it, any other the text.
 */
export function writeRich(text: string, html: string): Promise<void> {
  const item = new ClipboardItem({
    "text/plain": new Blob([text], { type: "text/plain" }),
    "text/html": new Blob([html], { type: "text/html" }),
  });
  return navigator.clipboard.write([item]);
}

/** What a picture of the system's clipboard gives: its pixels and its size. */
export interface Pixels {
  /** Red, green, blue and alpha of each pixel. */
  rgba(): Promise<Uint8Array>;
  /** Its width and height in pixels. */
  size(): Promise<{ width: number; height: number }>;
}

/** A picture given as pixels (what the Tauri plugin reads) as a PNG file; `null` when it cannot be. */
export async function pngOf(image: Pixels): Promise<Blob | null> {
  try {
    // The pixels go on a canvas of the page, which writes them as a PNG.
    const [pixels, size] = await Promise.all([image.rgba(), image.size()]);
    const canvas = new OffscreenCanvas(size.width, size.height);
    const drawn = new ImageData(new Uint8ClampedArray(pixels), size.width, size.height);
    canvas.getContext("2d")?.putImageData(drawn, 0, 0);
    return await canvas.convertToBlob({ type: "image/png" });
  } catch {
    return null;
  }
}

/**
 * What the clipboard holds, in an app: its plugin reads text and pictures, and the program the HTML (`pasted.rs`). The
 * page's own clipboard is not asked: a web view gives it only at once after a key, and refuses it a moment later.
 */
export async function contentsInApp(readText: () => Promise<string>, readHtml: () => Promise<string>, readImage: () => Promise<Pixels>): Promise<ClipboardContents> {
  const nothing = () => "";
  const [text, html] = await Promise.all([readText().catch(nothing), readHtml().catch(nothing)]);
  // A browser's "copy image" gives a picture, and HTML that is its tag alone.
  const picture = text === "" ? await readImage().then(pngOf, () => null) : null;
  return { text, html, picture };
}
