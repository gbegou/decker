// Panels that can have a window of their own: which ones, where the person keeps each, and
// the address of the window.
//
// A panel (the notation manager, the bibliography manager) is shown in one of two places:
// *docked*, beside the pages of the main window, or in a window of its own. Both show the
// same component of the same session; only where it sits differs. Making another panel
// detachable is adding one line to `DETACHABLE`, with the component in `registry.ts`: the
// commands, the address, the window and the memory of the person's choice work from it.
//
// What the person chose is kept in the storage of the web view, like the name and the
// documents opened lately (`settings/settings.ts`): the functions take the storage as an
// argument so that tests can give them one of their own.

import type { Storage } from "../settings/settings";
import type { SessionId } from "../wire/SessionId";
import type { Words } from "../words/en";

/** The places a panel can be. */
export type Placement = "window" | "docked";

/** A panel that can have a window of its own. */
export interface Detachable {
  /** Its name: in the address of its window, and in the requests windows make of one another. */
  id: string;
  /** Its words for the title of its window (`notations.title`). */
  title: keyof Words;
  /** How big its window is the first time, in pixels. */
  size: { width: number; height: number };
}

/** The panels that can have a window. They open in one by default (see `placementOf`). */
export const DETACHABLE: readonly Detachable[] = [
  { id: "notations", title: "notations.title", size: { width: 920, height: 680 } },
  { id: "bibliography", title: "bibliography.title", size: { width: 920, height: 680 } },
];

/** The declaration of the panel with a name; `undefined` for a panel that cannot be detached. */
export function detachable(id: string): Detachable | undefined {
  return DETACHABLE.find((panel) => panel.id === id);
}

/** Where the person keeps a panel: in a window of its own unless they docked it. */
export function placementOf(storage: Storage, id: string): Placement {
  return readJson(storage, "decker.panels")[id] === "docked" ? "docked" : "window";
}

/** Remembers where the person wants a panel. */
export function setPlacement(storage: Storage, id: string, placement: Placement): void {
  storage.setItem("decker.panels", JSON.stringify({ ...readJson(storage, "decker.panels"), [id]: placement }));
}

/** Where and how big a window was, in pixels of the page (not of the screen). */
export interface Frame {
  width: number;
  height: number;
  /** The place of its top left corner on the screen; absent when it was never moved. */
  x?: number;
  y?: number;
}

/** The size and place the person left a panel's window at; `null` when they never did. */
export function frameOf(storage: Storage, id: string): Frame | null {
  const kept = readJson(storage, "decker.panelFrames")[id];
  if (typeof kept !== "object" || kept === null) return null;
  const { width, height, x, y } = kept as Record<string, unknown>;
  if (typeof width !== "number" || typeof height !== "number" || width < 200 || height < 150) return null;
  return {
    width,
    height,
    ...(typeof x === "number" && typeof y === "number" ? { x, y } : {}),
  };
}

/** Remembers where a panel's window is and how big, merged with what was kept before. */
export function setFrame(storage: Storage, id: string, frame: Partial<Frame>): void {
  const before = frameOf(storage, id) ?? {};
  const frames = readJson(storage, "decker.panelFrames");
  storage.setItem("decker.panelFrames", JSON.stringify({ ...frames, [id]: { ...before, ...frame } }));
}

/** What is kept under a name, as an object; empty when it is missing or not an object. */
function readJson(storage: Storage, name: string): Record<string, unknown> {
  try {
    const kept: unknown = JSON.parse(storage.getItem(name) ?? "{}");
    return typeof kept === "object" && kept !== null && !Array.isArray(kept) ? (kept as Record<string, unknown>) : {};
  } catch {
    // Not JSON (written by hand, or by another version): nothing is remembered.
    return {};
  }
}

/** The name Tauri knows a panel's window by: one for each panel of each session. */
export function windowLabel(id: string, session: SessionId): string {
  return `panel-${id}-${session}`;
}

/** What the address of a panel's window says. */
export interface PanelRequest {
  /** Which panel. */
  panel: string;
  /** The session it is a window of. */
  session: SessionId;
  /** Whether it opens on the form of a new entry (Insert > New notation). */
  create: boolean;
}

/**
 * The address of a panel's window: the page the main window is, with the panel and the
 * session to follow. `search` and `pathname` are those of the main window's address, so
 * that what it was given (the port of `decker serve`) goes along.
 */
export function panelAddress(search: string, pathname: string, request: PanelRequest): string {
  const query = new URLSearchParams(search);
  query.delete("open");
  query.set("panel", request.panel);
  query.set("session", String(request.session));
  if (request.create) query.set("new", "1");
  else query.delete("new");
  return `${pathname}?${query.toString()}`;
}

/** What an address asks for: a panel's window, or `null` for the page of the app itself. */
export function panelRequestOf(search: string): PanelRequest | null {
  const query = new URLSearchParams(search);
  const panel = query.get("panel");
  const session = Number(query.get("session"));
  if (!panel || !detachable(panel) || !Number.isInteger(session) || session < 1) return null;
  return { panel, session: session as SessionId, create: query.get("new") === "1" };
}

/** The title of a panel's window: what it is, then which document. */
export function windowTitle(panelName: string, documentName: string): string {
  return `${panelName} — ${documentName}`;
}
