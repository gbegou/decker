// What the list of Pythons shows, and what is asked of the host when a line is chosen.

import { describe, expect, it } from "vitest";
import type { Backend } from "../backend/backend";
import type { Call } from "../wire/Call";
import type { PythonList } from "../wire/PythonList";
import type { Reply } from "../wire/Reply";
import { pythonName, Pythons } from "./pythons.svelte";

const conda = { path: "/conda/bin/python", name: "thesis", version: "3.12.4", kind: "Conda", problem: null } as const;
const old = { path: "/usr/bin/python3.8", name: "", version: "3.8.2", kind: "System", problem: "Macros need Python 3.10 or newer." } as const;
const own = { path: "/settings/python-runtime/bin/python3", name: "", version: "3.13.0", kind: "Own", problem: null } as const;

/** The Pythons of a window whose host answers with this list; what was asked is kept. */
function pythons(list: PythonList): { list: Pythons; asked: Call[] } {
  const asked: Call[] = [];
  const used = { path: null, version: null, kind: null, name: "", chosen: false, for_document: false, problem: "No Python." };
  const call = async (call: Call): Promise<Reply> => {
    asked.push(call);
    if (call.type === "MacroPythons") return { type: "MacroPythons", value: list };
    if (call.type === "MacroInterpreter") return { type: "MacroInterpreter", value: used };
    if (call.type === "GetPython") return { type: "Path", value: own.path };
    return { type: "Done" };
  };
  return { list: new Pythons({ call } as unknown as Backend, 1), asked };
}

/** Opens the list and waits for the answers. */
async function shown(list: Pythons, then?: () => unknown): Promise<void> {
  list.show(then);
  await new Promise((resolve) => setTimeout(resolve));
}

describe("the list of Pythons", () => {
  it("names each by its version and its environment", () => {
    expect([conda, old, own].map(pythonName)).toEqual(["Python 3.12.4 (thesis)", "Python 3.8.2", "decker's Python 3.13.0"]);
  });

  it("offers decker's own first, and gives the reason of one that cannot be chosen", async () => {
    const { list } = pythons({ pythons: [conda, old], offer: { version: "3.14.1", size: 24_600_000, update: false }, removable: false });
    await shown(list);
    const lines = list.lines();
    expect(lines.map((line) => line.key)).toEqual(["path", "get", conda.path, old.path]);
    expect(lines[1]?.name).toBe("Get decker's Python (about 25 MB)");
    expect(lines[3]).toMatchObject({ enabled: false, detail: old.problem });
  });

  it("moves no line while it looks, and has the last commands at the end of it", async () => {
    const { list } = pythons({ pythons: [conda], offer: { version: "3.14.1", size: 24_600_000, update: false }, removable: true });
    list.show();
    expect([list.looking, list.lines().map((line) => line.key)]).toEqual([true, ["path"]]);
    await new Promise((resolve) => setTimeout(resolve));
    expect([list.looking, list.lines().map((line) => line.key)]).toEqual([false, ["path", "get", conda.path, "remove"]]);
    // Opened again, it has the lines of before, but for those that a new Python would push down.
    list.show();
    expect(list.lines().map((line) => line.key)).toEqual(["path", "get", conda.path]);
  });

  it("uses decker's own once it is got, then runs the macro that waited", async () => {
    const { list, asked } = pythons({ pythons: [], offer: { version: "3.14.1", size: 24_600_000, update: false }, removable: false });
    let ran = 0;
    await shown(list, () => (ran += 1));
    await list.lines()[1]?.go();
    expect(asked).toContainEqual({ type: "SetMacroInterpreter", value: { path: own.path, session: 1, for_document: false } });
    expect([ran, list.open]).toEqual([1, false]);
  });

  it("asks one question when nothing on the computer can run macros, and the list when something can", async () => {
    const offer = { version: "3.14.1", size: 24_600_000, update: false };
    const { list } = pythons({ pythons: [old], offer, removable: false });
    await shown(list, () => null);
    expect([list.asks, list.getting]).toEqual([true, "Get decker's Python (about 25 MB)"]);
    list.choosing = true;
    expect(list.asks).toBe(false);
    const { list: other } = pythons({ pythons: [conda], offer, removable: false });
    await shown(other, () => null);
    expect(other.asks).toBe(false);
  });

  it("says that macros need Python once something does, until the person puts it off", async () => {
    const { list } = pythons({ pythons: [], offer: { version: "3.14.1", size: 24_600_000, update: false }, removable: false });
    await list.find();
    expect(list.notice).toBe(false);
    await list.need();
    expect(list.notice).toBe(true);
    list.notNow();
    expect(list.notice).toBe(false);
  });

  it("is as it was when the person gives up", async () => {
    const { list, asked } = pythons({ pythons: [], offer: { version: "3.14.1", size: 24_600_000, update: false }, removable: false });
    await shown(list);
    const got = list.lines()[1]?.go();
    await list.giveUp();
    await got;
    expect(asked.map((call) => call.type)).toEqual(["MacroPythons", "MacroInterpreter", "GetPython", "StopPython"]);
    expect([list.progress, list.problem, list.open]).toEqual([null, null, true]);
  });

  it("updates decker's own without changing what is chosen", async () => {
    const { list, asked } = pythons({ pythons: [own, conda], offer: { version: "3.14.1", size: 24_600_000, update: true }, removable: true });
    await shown(list);
    expect(list.lines().map((line) => line.key)).toEqual(["path", own.path, "update", conda.path, "remove"]);
    await list.lines()[2]?.go();
    expect(asked.some((call) => call.type === "SetMacroInterpreter")).toBe(false);
    expect(list.open).toBe(true);
    // The last word of the host about it, heard after its answer.
    list.hear(5, 10);
    expect(list.progress).toBe(null);
  });
});
