// What is known of a picture wherever it is used (its caption, its credit), as the panels of
// decker Write and decker Stage read and change it. The session keeps it (`Metadata.pictures`).

import type { Figure } from "../wire/Figure";
import type { PictureChange } from "../wire/PictureChange";
import { plainOf } from "./plain";
import type { PictureInfo } from "../wire/PictureInfo";
import type { KeptPicture } from "../wire/KeptPicture";
import type { PictureThere } from "../wire/PictureThere";
import type { TextsHere } from "../wire/TextsHere";
import type { Text } from "../wire/Text";

/** What a panel asks about a picture of an open file: a document, a presentation, a drawing (`session/openFile.svelte.ts`). */
export interface PictureCalls {
  /** What the file of the picture says of itself. */
  pictureSays(file: string): Promise<PictureInfo | null>;
  /** What the person's library says of it, beside the caption printed under it here; `null` when it is not there. */
  pictureThere(file: string, caption: Text): Promise<PictureThere | null>;
  /** Sends it to the person's library, with what is said of it here; `replace` changes what the library says otherwise. */
  sendPicture(file: string, texts: TextsHere, replace: boolean): Promise<KeptPicture | null>;
  /** Grows when the library changed. */
  readonly libraryRevision?: number;
}

/** What is known of the picture of a file; empty when nothing is. */
export function infoOf(pictures: PictureInfo[] | null, file: string): PictureInfo {
  const known = pictures?.find((info) => info.file === file);
  return known ?? { file, caption: [], credit: { author: "", license: "", link: "" } };
}

/** What the file of a picture says that is not known of it yet: only that is offered; `null` when it is nothing. */
export function offered(info: PictureInfo, said: PictureInfo | null): Partial<PictureChange> | null {
  if (!said) return null;
  const change: Partial<PictureChange> = {};
  if (info.caption.length === 0 && said.caption.length > 0) change.caption = said.caption;
  for (const field of ["author", "license", "link"] as const) {
    if (info.credit[field] === "" && said.credit[field] !== "") change[field] = said.credit[field];
  }
  return Object.keys(change).length > 0 ? change : null;
}

/** What the library says otherwise than is known here, as the change that takes it; `null` when it is nothing. */
export function libraryOffer(there: PictureThere | null): Partial<PictureChange> | null {
  if (!there) return null;
  const nothing = { file: there.file, caption: [], credit: { author: "", license: "", link: "" } };
  return offered(nothing, there.differs);
}

/** An offer in words, on one line. */
export function offerWords(offer: Partial<PictureChange>): string {
  return [offer.caption && plainOf(offer.caption), offer.author, offer.license, offer.link].filter(Boolean).join(" · ");
}

/**
 * The change of one field of a picture. Only that field is sent: two fields typed quickly one after
 * the other would undo each other if each came with the others as last seen.
 */
export function changeOf(file: string, change: Partial<PictureChange>): PictureChange {
  return { file, caption: null, author: null, license: null, link: null, printed: null, ...change };
}

// A window shows a change at once and sends the next one from what it shows. A figure is sent whole: were
// its captions still those from before, a box ticked right after a caption was typed would undo the caption.

/** Where the words under a picture of a figure are: the figure itself when it has one picture, else the panel. */
const wordsOf = (figure: Figure, rank: number): { caption: Text } | undefined =>
  figure.pictures.length === 1 ? figure : figure.pictures[rank];

/** Has the words of a figure follow a change of what is known of a picture, as the session will: see `set_picture_info`. */
export function followCaption(figure: Figure, known: PictureInfo[] | null, change: PictureChange): void {
  const own = infoOf(known, change.file).caption;
  const old = own.length > 0 ? own : (change.printed ?? []);
  if (change.caption === null || old.length === 0) return;
  for (const [rank, picture] of figure.pictures.entries()) {
    const words = wordsOf(figure, rank);
    if (picture.source !== change.file || !words || JSON.stringify(words.caption) !== JSON.stringify(old)) continue;
    words.caption = change.caption;
  }
}

/** Shows the caption of a picture under it, or not, as the session will: see `show_picture_caption`. */
export function showCaption(figure: Figure, known: PictureInfo[] | null, rank: number, shown: boolean): void {
  const words = wordsOf(figure, rank);
  const file = figure.pictures[rank]?.source;
  if (!words || file === undefined || shown !== (words.caption.length === 0)) return;
  words.caption = shown ? infoOf(known, file).caption : [];
}

/** What is known of the pictures once a change is made. */
export function withChange(known: PictureInfo[], change: PictureChange): PictureInfo[] {
  const old = infoOf(known, change.file);
  const { author, license, link } = old.credit;
  const credit = { author: change.author ?? author, license: change.license ?? license, link: change.link ?? link };
  const info = { file: change.file, caption: change.caption ?? old.caption, credit };
  return [...known.filter((other) => other.file !== change.file), info];
}
