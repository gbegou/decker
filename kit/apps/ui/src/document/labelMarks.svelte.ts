// The labels in the margin of the pages (View, Show labels), as LaTeX's `showkeys` writes them.
//
// The pages ask where they are, for the pages on screen only (`refresh`), a moment after the last
// change, as for the marks of the find bar (found.svelte.ts). The window draws them: they are
// never printed.

import type { Backend } from "../backend/backend";
import type { LabelMark } from "../wire/LabelMark";
import type { SessionId } from "../wire/SessionId";

export class LabelMarks {
  /** Whether they show. */
  on = $state(false);
  /** Those of the pages shown, from the top, as the host last said. */
  marks = $state.raw<LabelMark[]>([]);
  /** The number of the last question: an older answer is dropped. */
  private asked = 0;

  constructor(private readonly backend: Backend, private readonly session: SessionId) {}

  /** Shows them or takes them away. */
  toggle(): void {
    this.on = !this.on;
    this.asked += 1;
    this.marks = [];
  }

  /** Asks for those of the pages `first` to `last`, and keeps the answer. */
  async refresh(first: number, last: number): Promise<void> {
    if (!this.on) return;
    const asking = ++this.asked;
    const reply = await this.backend.call({ type: "LabelMarks", value: { session: this.session, first, last } });
    if (asking === this.asked && reply.type === "LabelMarks") this.marks = reply.value;
  }
}
