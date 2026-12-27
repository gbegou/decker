// The names of the open documents, where two of them may have the same: a "paper" in each of two folders.

import type { OpenPlace } from "../wire/OpenPlace";

/** The folders of a path, the nearest first. */
const foldersOf = (path: string): string[] => path.split(/[\\/]/).slice(0, -1).filter((part) => part !== "").reverse();

/**
 * The same places, those that share a name with another of `all` with the nearest folder that tells them
 * apart: "paper (thesis)" and "paper (drafts)".
 */
export function toldApart(places: OpenPlace[], all: OpenPlace[] = places): OpenPlace[] {
  return places.map((place) => {
    const same = all.filter((other) => other.name === place.name && other.place !== place.place).map((other) => foldersOf(other.place));
    if (same.length === 0) return place;
    const mine = foldersOf(place.place);
    const rank = mine.findIndex((folder, rank) => same.every((theirs) => theirs[rank] !== folder));
    return { ...place, name: `${place.name} (${rank < 0 ? place.place : mine[rank]})` };
  });
}
