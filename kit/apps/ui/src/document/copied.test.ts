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
    if (call.type === "SaveAs") {
      return call.value.path === "taken" ? { type: "Failed", value: "It is there already." } : { type: "Path", value: "/work/b" };
    }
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
      numbers_on_demand: false,
      chapters: { all: 0, in_files: 0 },
      old_numbers: false,
      undo: null,
      redo: null,
      misspelt: null,
    } as Delta;
    listeners.forEach((listener) => listener({ session, event: { type: "Delta", value } } as Push));
  };
  return { backend: { call, listen } as unknown as Backend, say };
}

test("a document saved under another name goes on with its pages and its session", async () => {
  const { backend, say } = program();
  const open = await OpenDocument.open(backend, "a.dkw", "", "");
  say(1, 6);
  open.recovery = true;
  await open.saveAs("b.dkw");
  expect([open.session, open.path, open.name, open.folder]).toEqual([1, "b.dkw", "b", "/work/b"]);
  expect(open.counts?.words).toBe(6);
  // The work of an earlier run was that of the file left behind.
  expect(open.recovery).toBe(false);
});

test("a copy that cannot be made leaves the document where it is", async () => {
  const { backend } = program();
  const open = await OpenDocument.open(backend, "a.dkw", "", "");
  await expect(open.saveAs("taken")).rejects.toThrow("It is there already.");
  expect(open.path).toBe("a.dkw");
});
