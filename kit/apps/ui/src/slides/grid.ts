// The keys in a grid of tiles whose number of columns depends on the room there is.

/** How many tiles a row holds, as they are laid out now. */
export function columnsOf(tiles: readonly HTMLElement[]): number {
  return Math.max(1, tiles.filter((tile) => tile.offsetTop === tiles[0]?.offsetTop).length);
}

/** The tile a key goes to from the one at `at`; `null` when the key is none of the grid's, or leaves it. */
export function gridStep(key: string, at: number, count: number, columns: number): number | null {
  const by = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -columns, ArrowDown: columns }[key];
  if (by === undefined) return null;
  const to = at + by;
  if (to >= 0 && to < count) return to;
  // Down from a full row to one that ends before: its last tile.
  const row = (tile: number) => Math.floor(tile / columns);
  return key === "ArrowDown" && row(at) < row(count - 1) ? count - 1 : null;
}
