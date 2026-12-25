// What the window of a presentation knows about spelling, and what it asks the session.
//
// The session reports misspelled words with its deltas (`receive`), by slide. Where those of
// the slide shown are on its page is asked a moment after the page changed (`refresh`), never
// for each key. The calls and the switch are shared with documents
// (`spelling/spell.svelte.ts`). The pure logic is in `spelling.ts`.

import { Spell } from "../spelling/spell.svelte";
import type { SlideMisspellings } from "../wire/SlideMisspellings";
import type { SlideSite } from "../wire/SlideSite";
import type { SlideSquiggle } from "../wire/SlideSquiggle";
import type { SpellPlace } from "../wire/SpellPlace";
import { applySlideMisspellings, type SlideWords } from "./spelling";

/** A place in a text of a slide (or its notes), as the calls about a word name it. */
export const slidePlace = (site: SlideSite, offset: number): SpellPlace => ({ type: "Slide", value: { site, offset } });

export class SlideSpell extends Spell {
  /** The misspelled words of the slides that have some, as the session last reported. */
  words = $state.raw<SlideWords>(new Map());
  /** Where the words of the slide shown are on its page, as the host last said. */
  squiggles = $state.raw<SlideSquiggle[]>([]);

  /** The number of the last question about boxes: an older answer is dropped. */
  private asked = 0;

  protected clear(): void {
    this.words = new Map();
    this.squiggles = [];
  }

  /** Takes in what a delta said about spelling (`null` when it said nothing). */
  receive(reported: SlideMisspellings | null): void {
    if (reported === null || !this.on) return;
    this.words = applySlideMisspellings(this.words, reported);
    // A slide that is clean now has no line left, without waiting for new boxes.
    this.squiggles = this.squiggles.filter((squiggle) => this.words.has(squiggle.slide));
    this.missing(reported.no_dictionary);
  }

  /** Asks where the misspelled words of the slide at a rank are, and keeps the answer. */
  async refresh(rank: number): Promise<void> {
    const asking = ++this.asked;
    const reply = await this.backend.call({ type: "Squiggles", value: { session: this.session, first: rank, last: rank } });
    if (asking !== this.asked || !this.on) return;
    if (reply.type === "SlideSquiggles") this.squiggles = reply.value;
  }
}
