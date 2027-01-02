// The macro that runs on an open file, and the save asked meanwhile.
//
// A macro is one step of undo, and is taken back whole when it fails: a file saved in the middle of it would hold half
// of its work. So **Save** waits until the macro has ended, whichever way, and the window says that it waits
// (`parts/FileNews.svelte`).

import type { MacroEvent } from "../wire/MacroEvent";

/** The macro that runs, by its name, and whether it waits for an answer of the person. */
export interface MacroNow {
  name: string;
  asks: boolean;
}

export class RunningMacro {
  /** The macro that runs; `null` when none does. */
  now = $state.raw<MacroNow | null>(null);
  /** Whether the person asked to save meanwhile. */
  saveWaits = $state(false);

  constructor(
    /** Saves the file. */
    private readonly saveNow: () => void,
  ) {}

  /** Saves, now or when the macro has ended. */
  save(): void {
    if (this.now) this.saveWaits = true;
    else this.saveNow();
  }

  /** Takes in what the host says of the macro. */
  follow(event: MacroEvent): void {
    if (event.type === "Started") this.now = { name: event.value.name, asks: false };
    else if (event.type === "Asks" && this.now) this.now = { ...this.now, asks: true };
    // It prints again: it has had its answer.
    else if (event.type === "Output" && this.now?.asks) this.now = { ...this.now, asks: false };
    else if (event.type === "Finished") this.ended();
  }

  private ended(): void {
    this.now = null;
    const waits = this.saveWaits;
    this.saveWaits = false;
    if (waits) this.saveNow();
  }
}
