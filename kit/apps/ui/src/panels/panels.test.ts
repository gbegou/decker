// The panels' places: what the person chose is kept, an address says which panel's window it is,
// and the main window opens, docks and detaches through the windows it is given.

import { describe, expect, it } from "vitest";
import {
  detachable,
  frameOf,
  panelAddress,
  panelRequestOf,
  placementOf,
  setFrame,
  setPlacement,
  windowLabel,
  windowTitle,
} from "./panels";
import { popupFeatures } from "./windows";

/** A storage that keeps its texts in memory, as `localStorage` does. */
function memory(): { getItem(name: string): string | null; setItem(name: string, value: string): void } {
  const kept = new Map<string, string>();
  return { getItem: (name) => kept.get(name) ?? null, setItem: (name, value) => void kept.set(name, value) };
}

describe("where a panel is kept", () => {
  it("opens in a window of its own until the person docks it", () => {
    const storage = memory();
    expect(placementOf(storage, "notations")).toBe("window");
    setPlacement(storage, "notations", "docked");
    expect(placementOf(storage, "notations")).toBe("docked");
    // The other panel is not moved with it.
    expect(placementOf(storage, "bibliography")).toBe("window");
    setPlacement(storage, "notations", "window");
    expect(placementOf(storage, "notations")).toBe("window");
  });

  it("forgets what is kept when it is not what it should be", () => {
    const storage = memory();
    storage.setItem("decker.panels", "not json");
    expect(placementOf(storage, "notations")).toBe("window");
    storage.setItem("decker.panels", "[1]");
    expect(placementOf(storage, "notations")).toBe("window");
  });

  it("remembers the size and place of a window, updating what changed", () => {
    const storage = memory();
    expect(frameOf(storage, "notations")).toBeNull();
    setFrame(storage, "notations", { width: 1000, height: 700 });
    expect(frameOf(storage, "notations")).toEqual({ width: 1000, height: 700 });
    setFrame(storage, "notations", { x: 40, y: 60 });
    expect(frameOf(storage, "notations")).toEqual({ width: 1000, height: 700, x: 40, y: 60 });
    // A window that was closed small is not remembered as a speck.
    setFrame(storage, "bibliography", { width: 10, height: 10 });
    expect(frameOf(storage, "bibliography")).toBeNull();
  });
});

describe("the address of a panel's window", () => {
  it("keeps what the main page was given and names the panel and the session", () => {
    const address = panelAddress("?serve=4781&open=%2Ftmp%2Fa", "/", { panel: "notations", session: 3, create: false });
    const query = new URLSearchParams(address.split("?")[1]);
    expect(address.startsWith("/?")).toBe(true);
    expect(query.get("serve")).toBe("4781");
    expect(query.get("open")).toBeNull();
    expect(query.get("panel")).toBe("notations");
    expect(query.get("session")).toBe("3");
    expect(query.get("new")).toBeNull();
  });

  it("is read back, with the new entry it asks for", () => {
    const address = panelAddress("?serve=1", "/index.html", { panel: "bibliography", session: 7, create: true });
    expect(panelRequestOf(address.slice(address.indexOf("?")))).toEqual({
      panel: "bibliography",
      session: 7,
      create: true,
    });
  });

  it("is the page of the app when it names no panel that can be detached", () => {
    expect(panelRequestOf("?serve=1")).toBeNull();
    expect(panelRequestOf("?panel=outline&session=1")).toBeNull();
    expect(panelRequestOf("?panel=notations&session=0")).toBeNull();
    expect(panelRequestOf("?panel=notations")).toBeNull();
  });

  it("gives each panel of each session a window name of its own", () => {
    expect(windowLabel("notations", 3)).toBe("panel-notations-3");
    expect(windowLabel("notations", 4)).not.toBe(windowLabel("notations", 3));
    expect(windowLabel("bibliography", 3)).not.toBe(windowLabel("notations", 3));
  });

  it("titles the window with the panel and the document", () => {
    expect(windowTitle("Notations", "Thesis")).toBe("Notations — Thesis");
  });

  it("knows which panels can be detached", () => {
    expect(detachable("notations")?.id).toBe("notations");
    expect(detachable("outline")).toBeUndefined();
  });

  it("opens a browser page as a window of the size the person left", () => {
    expect(popupFeatures({ width: 800, height: 600, x: 10, y: 20 })).toBe("popup,width=800,height=600,left=10,top=20");
    expect(popupFeatures(null)).toBe("popup,width=920,height=680");
  });
});
