// The component each detachable panel shows, by the panel's name.
//
// Declaring a panel as detachable takes two lines: its entry in `DETACHABLE` (`panels.ts`) and
// its component here. Both the docked panel (beside the pages) and the panel's own window draw
// the same component with the same props; nothing else is written per panel.

import type { Component } from "svelte";
import { OpenDocument } from "../document/open.svelte";
import Bibliography from "../parts/bibliography/Bibliography.svelte";
import Notations from "../parts/notations/Notations.svelte";
import type { SharedFile } from "../session/shared.svelte";

/** What every detachable panel takes: the file, and what the two places differ in. */
export interface PanelProps {
  /** The document or presentation the panel shows: the session's end of this window. */
  document: SharedFile;
  /** Grows when a new entry is asked for: the panel opens its form. */
  newRequest?: number;
  /** Called after a click that goes to the pages, so that the pages get the keyboard. */
  onwent?: () => void;
  /** Whether the panel is in a window of its own. */
  windowed?: boolean;
  /** Moves the panel between the side of the pages and a window of its own. */
  onplace?: () => void;
}

/** The component of a panel in `DETACHABLE` for a file; `undefined` when a file of its kind has no such panel. */
export function componentOf(id: string, file: SharedFile): Component<PanelProps> | undefined {
  if (id === "notations") return Notations;
  // The bibliography of a presentation is changed in decker Library.
  if (id === "bibliography" && file instanceof OpenDocument) return Bibliography as Component<never> as Component<PanelProps>;
  return undefined;
}
