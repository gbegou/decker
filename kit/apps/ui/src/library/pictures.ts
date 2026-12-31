// Which pictures of a library are listed: those that have the words searched for and the keywords chosen.

import { byKeywords } from "../parts/bibliography/keywords";
import type { PictureRow } from "../wire/PictureRow";
import { matching } from "./search";

/** The pictures that have every word of `query`, anywhere in what is known of them, and every keyword of `wanted`. */
export function listedPictures(pictures: PictureRow[], query: string, wanted: string[]): PictureRow[] {
  return matching(byKeywords(pictures, wanted), query, ({ file, caption, credit, license, alt, keywords }) => [file, caption, credit, license, alt, ...keywords].join("\n"));
}
