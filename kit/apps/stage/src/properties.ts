// Whether the panel Properties shows when a presentation opens. In a small window, or one enlarged to 200 %, it would take
// half of the room and leave the slide the size of a stamp: it starts closed there, until the person wants it.

import type { Storage } from "$ui/settings/settings";

/** The width, in CSS pixels, under which a window is small. Enlarged to 200 %, a window of 1300 pixels has 650. */
export const SMALL = 800;

/** The name the choice is kept under: that of small windows only, where a large one always starts with the panel. */
const KEPT = "decker.stage.properties.small";

/** Whether the panel shows in a window this wide that just opened. */
export function startsOpen(storage: Storage, width: number): boolean {
  return width >= SMALL || storage.getItem(KEPT) === "open";
}

/** Keeps what the person just chose, when the window is small. */
export function keepChoice(storage: Storage, width: number, isOpen: boolean): void {
  if (width < SMALL) storage.setItem(KEPT, isOpen ? "open" : "closed");
}
