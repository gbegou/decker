// What is known of a picture wherever it is used (its caption, its credit), as the panels of
// decker Write and decker Stage read and change it. The session keeps it (`Metadata.pictures`).

import type { PictureChange } from "../wire/PictureChange";
import type { PictureInfo } from "../wire/PictureInfo";

/** What is known of the picture of a file; empty when nothing is. */
export function infoOf(pictures: PictureInfo[] | null, file: string): PictureInfo {
  const known = pictures?.find((info) => info.file === file);
  return known ?? { file, caption: [], credit: { author: "", license: "", link: "" } };
}

/**
 * The change of one field of a picture. Only that field is sent: two fields typed quickly one after
 * the other would undo each other if each came with the others as last seen.
 */
export function changeOf(file: string, change: Partial<PictureChange>): PictureChange {
  return { file, caption: null, author: null, license: null, link: null, ...change };
}
