// What the find and replace bar needs from what it searches: a document or a presentation.

import type { Query } from "../wire/Query";

/** Something words are looked for in. `Place` is where a find is, as its session names it. */
export interface Finder<Place> {
  /** The number of its state: the words are looked for again when it moves. */
  readonly revision: number;
  /** Every place where the words are, in reading order. */
  find(query: Query): Promise<Place[]>;
  /** Marks every find of a query where it is read; `null` takes the marks away. */
  mark?(query: Query | null): void;
  /** Shows a find, selected; `null` when none is current any more. */
  show(place: Place | null): void;
  /** Puts other words in the place of a find. */
  replace(place: Place, words: string): void;
  /** Puts other words in the place of every find, as one step to undo. */
  replaceAll(query: Query, words: string): void;
  /** The title block, whose words are written in a panel and are not among the finds. */
  readonly titleBlock?: {
    /** Whether it has the words. */
    has(query: Query): Promise<boolean>;
    /** Puts other words in the place of these. */
    replace(query: Query, words: string): void;
    /** Shows where it is written. */
    show(): void;
  };
}
