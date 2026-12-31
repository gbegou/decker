// Which pictures of a library are listed: those that have the words searched for and the keywords chosen.

import { byKeywords, fold } from "../parts/bibliography/keywords";
import type { PictureRow } from "../wire/PictureRow";

/** The pictures that have every word of `query`, anywhere in what is known of them, and every keyword of `wanted`. */
export function listedPictures(pictures: PictureRow[], query: string, wanted: string[]): PictureRow[] {
  const words = fold(query).split(/\s+/).filter((word) => word !== "");
  const known = ({ file, caption, credit, license, alt, keywords }: PictureRow): string => fold([file, caption, credit, license, alt, ...keywords].join("\n"));
  return byKeywords(pictures, wanted).filter((picture) => {
    const text = known(picture);
    return words.every((word) => text.includes(word));
  });
}
