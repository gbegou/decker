// Where the detachable panels of the main window are: beside the pages, or in a window of their own.
//
// One `Panels` belongs to one open document or presentation in the main window. It answers the commands
// ("View > Notations", "Insert > New entry") and the buttons of the panels ("Open in its own
// window"), and hears what the panels' windows ask of the main window ("Dock"). It knows
// nothing of any one panel: they are declared in `panels.ts`.
//
// The fields marked `$state` are Svelte "runes": a component that reads one is drawn again
// when it changes (that is why this file is called `.svelte.ts`).

import type { SharedFile } from "../session/shared.svelte";
import type { Storage } from "../settings/settings";
import type { WindowRequest } from "../wire/WindowRequest";
import { say } from "../words/words";
import { detachable, frameOf, placementOf, setPlacement, windowTitle } from "./panels";
import type { PanelWindows } from "./windows";

export class Panels {
  /** Which panels show beside the pages, by name. */
  docked = $state<Record<string, boolean>>({});
  /** For each panel, how many times a new entry was asked while it is docked: its form opens each time it grows. */
  creating = $state<Record<string, number>>({});

  /** Stops listening to the requests of the other windows. */
  private stop: () => void;

  constructor(
    private readonly document: SharedFile,
    private readonly windows: PanelWindows,
    private readonly storage: Storage,
  ) {
    this.stop = document.onWindowRequest((request) => this.hear(request));
  }

  /** Whether a panel shows beside the pages. */
  isDocked(id: string): boolean {
    return this.docked[id] === true;
  }

  /**
   * What "View > Notations" does: opens the panel's window, or brings it to the front, where
   * the person keeps it in a window; shows or hides it beside the pages where they docked it.
   */
  show(id: string): void {
    if (placementOf(this.storage, id) === "window") this.open(id, false);
    else this.docked[id] = !this.isDocked(id);
  }

  /** What "Insert > New entry" does: shows the panel, on the form of a new entry. */
  create(id: string): void {
    if (placementOf(this.storage, id) === "window") {
      this.open(id, true);
      // A window that is open already is told; one that opens now reads it in its address.
      this.document.tell({ type: "New", value: { panel: id } });
      return;
    }
    this.docked[id] = true;
    this.creating[id] = (this.creating[id] ?? 0) + 1;
  }

  /** The button "Open in its own window" of a docked panel: takes it away from the pages. */
  detach(id: string): void {
    setPlacement(this.storage, id, "window");
    this.docked[id] = false;
    this.open(id, false);
  }

  /** Takes in what another window asked of this one. Only "dock" concerns the panels. */
  private hear(request: WindowRequest): void {
    if (request.type === "Dock" && detachable(request.value.panel)) this.docked[request.value.panel] = true;
  }

  /** Opens a panel's window (or brings it forward) at the size and place the person left it. */
  private open(id: string, create: boolean): void {
    const panel = detachable(id);
    if (!panel) return;
    const title = windowTitle(say(panel.title), this.document.name);
    const size = frameOf(this.storage, id) ?? panel.size;
    this.windows.open({ panel: id, session: this.document.session, create }, title, size);
  }

  /** Closes the panels' windows of this document and stops listening: the document is closing. */
  dispose(): void {
    this.stop();
    this.windows.closeAll(this.document.session);
  }
}
