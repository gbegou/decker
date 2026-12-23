// Where a slide is in the source of a presentation (`presentation.toml`): each slide starts
// with a line `[[slides]]`.

/** The place in the source where the slide of a rank starts (0 for the first slide); 0 when there is none. */
export function slideInSource(text: string, rank: number | null): number {
  if (rank === null) return 0;
  return [...text.matchAll(/^\[\[slides\]\]/gm)][rank]?.index ?? 0;
}
