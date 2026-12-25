// What the window knows about spelling in an open document, and what it asks the session.
//
// The session reports misspelled words with its deltas (`receive`). Where they are on the
// pages is asked once a moment after the pages changed, for the pages on screen only
// (`refresh`), never for each key. The calls and the switch are shared with presentations
// (`spelling/spell.svelte.ts`). The pure logic is in `spelling.ts`.

import { Spell } from "../spelling/spell.svelte";
import type { FoundMisspelt } from "../wire/FoundMisspelt";
import type { Misspellings } from "../wire/Misspellings";
import type { Position } from "../wire/Position";
import type { SpellPlace } from "../wire/SpellPlace";
import type { Squiggle } from "../wire/Squiggle";
import { afterReport, applyMisspellings, type MisspeltWords } from "./spelling";

/** A place in a block of a document, as the calls about a word name it. */
export const documentPlace = (at: Position): SpellPlace => ({ type: "Document", value: at });

export class DocumentSpell extends Spell {
  /** The misspelled words of the blocks that have some, as the session last reported. */
  words = $state.raw<MisspeltWords>(new Map());
  /** Where those words are on the pages shown, as the host last said. */
  squiggles = $state.raw<Squiggle[]>([]);

  /**
   * What the last search for a misspelled word (F7) has to say: that it went round the end of
   * the document, or that nothing is misspelled. `null` when it has nothing to say. It goes
   * away by itself after a few seconds.
   */
  notice = $state<string | null>(null);

  /** The number of the last question about boxes: an older answer is dropped. */
  private asked = 0;
  /** The timer that takes the notice away. */
  private noticeTimer: ReturnType<typeof setTimeout> | undefined;

  protected clear(): void {
    this.words = new Map();
    this.squiggles = [];
  }

  /** Takes in what a delta said about spelling (`null` when it said nothing). */
  receive(reported: Misspellings | null): void {
    if (reported === null || !this.on) return;
    this.words = applyMisspellings(this.words, reported);
    this.squiggles = afterReport(this.squiggles, reported, this.words);
    this.missing(reported.no_dictionary);
  }

  /**
   * The misspelled word after the selection (`forward`) or before it, going round at the ends;
   * `null` when nothing is misspelled. The session finds it from the words it checked, so that
   * the order is the document's and not the one the pages happen to show.
   */
  async next(forward: boolean): Promise<FoundMisspelt | null> {
    const reply = await this.backend.call({ type: "NextMisspelt", value: { session: this.session, forward } });
    return reply.type === "NextMisspelt" ? reply.value : null;
  }

  /** Shows a notice in the status bar for a few seconds; `null` takes it away. */
  say(notice: string | null): void {
    clearTimeout(this.noticeTimer);
    this.notice = notice;
    if (notice !== null) this.noticeTimer = setTimeout(() => (this.notice = null), 5000);
  }

  /** Asks where the misspelled words of the pages `first` to `last` are, and keeps the answer. */
  async refresh(first: number, last: number): Promise<void> {
    const asking = ++this.asked;
    const reply = await this.backend.call({ type: "Squiggles", value: { session: this.session, first, last } });
    if (asking !== this.asked || !this.on) return;
    if (reply.type === "Squiggles") this.squiggles = reply.value;
  }
}
