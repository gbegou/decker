// The marks on the pages under every place the find bar found.
//
// The bar says what is looked for (`mark`); the pages ask where the finds are, for the pages on
// screen only (`refresh`), a moment after the last change, as they do for misspelled words.

import type { Backend } from "../backend/backend";
import type { Query } from "../wire/Query";
import type { SessionId } from "../wire/SessionId";
import type { Spot } from "../wire/Spot";

export class FoundMarks {
  /** What is looked for; `null` while the bar is closed or empty. */
  query = $state.raw<Query | null>(null);
  /** Where the finds are on the pages shown, as the host last said. */
  boxes = $state.raw<Spot[]>([]);
  /** The number of the last question: an older answer is dropped. */
  private asked = 0;

  constructor(private readonly backend: Backend, private readonly session: SessionId) {}

  /** Marks the finds of a query; `null` takes the marks away. */
  mark(query: Query | null): void {
    this.query = query?.words ? query : null;
    this.asked += 1;
    this.boxes = [];
  }

  /** Asks where the finds of the pages `first` to `last` are, and keeps the answer. */
  async refresh(first: number, last: number): Promise<void> {
    if (!this.query) return;
    const asking = ++this.asked;
    const reply = await this.backend.call({ type: "FoundBoxes", value: { session: this.session, query: this.query, first, last } });
    if (asking === this.asked && reply.type === "FoundBoxes") this.boxes = reply.value;
  }
}
