// The main window's panels: a command opens the window or toggles the docked panel according to
// where the person keeps it, "dock" asked by the window puts it beside the pages, and closing the
// document closes the windows.

import { describe, expect, it } from "vitest";
import type { OpenDocument } from "../document/open.svelte";
import type { WindowRequest } from "../wire/WindowRequest";
import { Panels } from "./panels.svelte";
import { setPlacement } from "./panels";
import type { PanelWindows } from "./windows";

/** A storage that keeps its texts in memory, as `localStorage` does. */
function memory(): { getItem(name: string): string | null; setItem(name: string, value: string): void } {
  const kept = new Map<string, string>();
  return { getItem: (name) => kept.get(name) ?? null, setItem: (name, value) => void kept.set(name, value) };
}

/** What a test wants to see of the main window's surroundings. */
function rig() {
  const opened: { panel: string; session: number; create: boolean; title: string }[] = [];
  const told: WindowRequest[] = [];
  const closed: number[] = [];
  const listeners = new Set<(request: WindowRequest) => void>();
  const document = {
    session: 5,
    name: "Thesis",
    tell: (request: WindowRequest) => told.push(request),
    onWindowRequest: (listener: (request: WindowRequest) => void) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  } as unknown as OpenDocument;
  const windows: PanelWindows = {
    open: (request, title) => opened.push({ ...request, title }),
    close: () => {},
    closeAll: (session) => closed.push(session),
    closeSelf: () => {},
    raiseSelf: () => {},
    remember: () => {},
  };
  const storage = memory();
  const panels = new Panels(document, windows, storage);
  /** What another window asks of this one. */
  const hear = (request: WindowRequest) => listeners.forEach((listen) => listen(request));
  return { panels, storage, opened, told, closed, hear };
}

describe("the panels of the main window", () => {
  it("open a window of their own by default, and again bring it forward", () => {
    const { panels, opened } = rig();
    panels.show("notations");
    panels.show("notations");
    expect(opened.map((one) => [one.panel, one.session, one.create, one.title])).toEqual([
      ["notations", 5, false, "Notations — Thesis"],
      ["notations", 5, false, "Notations — Thesis"],
    ]);
    expect(panels.isDocked("notations")).toBe(false);
  });

  it("toggle beside the pages when the person docked them", () => {
    const { panels, storage, opened } = rig();
    setPlacement(storage, "bibliography", "docked");
    panels.show("bibliography");
    expect(panels.isDocked("bibliography")).toBe(true);
    panels.show("bibliography");
    expect(panels.isDocked("bibliography")).toBe(false);
    expect(opened).toEqual([]);
  });

  it("open a new entry's form in the window, and tell one that is open already", () => {
    const { panels, opened, told } = rig();
    panels.create("notations");
    expect(opened[0]?.create).toBe(true);
    expect(told).toEqual([{ type: "New", value: { panel: "notations" } }]);
  });

  it("open a new entry's form in the docked panel by raising its request", () => {
    const { panels, storage } = rig();
    setPlacement(storage, "notations", "docked");
    panels.create("notations");
    panels.create("notations");
    expect(panels.isDocked("notations")).toBe(true);
    expect(panels.creating.notations).toBe(2);
  });

  it("detach a docked panel into a window and remember the choice", () => {
    const { panels, storage, opened } = rig();
    setPlacement(storage, "notations", "docked");
    panels.show("notations");
    panels.detach("notations");
    expect(panels.isDocked("notations")).toBe(false);
    expect(opened).toHaveLength(1);
    panels.show("notations");
    expect(opened).toHaveLength(2);
  });

  it("dock a panel when its window asks to", () => {
    const { panels, hear } = rig();
    hear({ type: "Dock", value: { panel: "bibliography" } });
    expect(panels.isDocked("bibliography")).toBe(true);
    // A panel that cannot be detached is not made up.
    hear({ type: "Dock", value: { panel: "nothing" } });
    expect(panels.isDocked("nothing")).toBe(false);
  });

  it("close the windows of the document when it is closed", () => {
    const { panels, closed } = rig();
    panels.dispose();
    expect(closed).toEqual([5]);
  });
});
