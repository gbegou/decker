import { expect, test } from "vitest";
import type { Backend, Listener } from "../backend/backend";
import type { Call } from "../wire/Call";
import type { Delta } from "../wire/Delta";
import type { Push } from "../wire/Push";
import type { Reply } from "../wire/Reply";
import { OpenDocument } from "./open.svelte";

/** A program that opens documents under the numbers 1, 2… and tells of them only when asked to. */
function program() {
  const listeners = new Set<Listener>();
  let sessions = 0;
  const call = async (call: Call): Promise<Reply> => {
    if (call.type !== "Open") return { type: "Done" };
    sessions += 1;
    return {
      type: "Opened",
      value: { session: sessions, kind: "Document", recovery: false, folder: "", source_only: false },
    } as unknown as Reply;
  };
  const listen = (listener: Listener) => (listeners.add(listener), () => void listeners.delete(listener));
  const say = (session: number, words: number) => {
    const value = {
      revision: 1,
      page_count: 1,
      pages: [{ index: 0, width: 595, height: 842, label: null, svg: `<svg>${words}</svg>` }],
      blank: [],
      diagnostics: [],
      counts: { words, characters: 0 },
      modified: false,
      undo: null,
      redo: null,
      misspelt: null,
    } as Delta;
    listeners.forEach((listener) => listener({ session, event: { type: "Delta", value } } as Push));
  };
  return { backend: { call, listen } as unknown as Backend, say };
}

test("a copy just saved shows the work until its own pages come, and a document just opened says nothing", async () => {
  const { backend, say } = program();
  const first = await OpenDocument.open(backend, "a.dkw", "", "");
  expect(first.counts).toBeNull();
  say(1, 6);
  const copy = await OpenDocument.open(backend, "b.dkw", "", "", first);
  expect(copy.counts?.words).toBe(6);
  expect(copy.pages[0]?.svg).toBe("<svg>6</svg>");
  say(2, 7);
  expect(copy.counts?.words).toBe(7);
  expect(copy.pages[0]?.svg).toBe("<svg>7</svg>");
  expect(first.counts?.words).toBe(6);
});
