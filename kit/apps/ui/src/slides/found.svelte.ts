// The marks on the slide shown, and in its notes, under every place the find bar found.
//
// The bar says what is looked for (`mark`); the canvas asks where the finds are, for the slide on
// screen only (`refresh`), a moment after the last change, as it does for misspelled words.

import type { Backend } from "../backend/backend";
import type { Query } from "../wire/Query";
import type { SessionId } from "../wire/SessionId";
import type { SlideSquiggle } from "../wire/SlideSquiggle";

export class SlideFinds {
  /** What is looked for; `null` while the bar is closed or empty. */
  query = $state.raw<Query | null>(null);
  /** Where the finds are on the slide asked for last. */
  finds = $state.raw<SlideSquiggle[]>([]);
  /** The number of the last question: an older answer is dropped. */
  private asked = 0;

  constructor(private readonly backend: Backend, private readonly session: SessionId) {}

  /** Marks the finds of a query; `null` takes the marks away. */
  mark(query: Query | null): void {
    this.query = query?.words ? query : null;
    this.asked += 1;
    this.finds = [];
  }

  /** Asks where the finds of the slide at a rank are, and keeps the answer. */
  async refresh(rank: number): Promise<void> {
    if (!this.query) return;
    const asking = ++this.asked;
    const reply = await this.backend.call({ type: "FoundBoxes", value: { session: this.session, query: this.query, first: rank, last: rank } });
    if (asking === this.asked && reply.type === "FoundOnSlides") this.finds = reply.value;
  }
}
