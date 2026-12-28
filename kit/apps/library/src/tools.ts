// What a window of decker Library lends to what it holds: the document its entries go to, the
// person's choices, and one place to say what was done or why it could not be.

import type { ManagerOptions } from "$ui/wire/ManagerOptions";
import type { OpenPlace } from "$ui/wire/OpenPlace";

/** What a job wrote: the sentence that says so, and the file, for the person to open. */
export interface Written {
  text: string;
  path: string;
}

export interface Tools {
  /** The document "Cite" and "Insert" go to; `null` when none is open. */
  readonly target: OpenPlace | null;
  /** The documents that are open. */
  readonly places: OpenPlace[];
  /** What the person chose about their libraries; `null` until it is known. */
  readonly options: ManagerOptions | null;
  /** Whether a box is open over the window: its keys are not for the list. */
  readonly covered: boolean;
  /** Takes new choices of the person. */
  chose(options: ManagerOptions): void;
  /**
   * Does something, after what was asked before; says the sentence it gives back, or why it could
   * not be done. A job must not wait for another `run`: that one waits for the job.
   */
  run(job: () => Promise<string | Written | null | void>): Promise<boolean>;
  /**
   * Puts entries in the document chosen, and cites them there (`insert`). What the document has
   * with another content is asked about.
   */
  use(names: string[], insert: boolean): Promise<void>;
}
