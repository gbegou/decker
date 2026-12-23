// What a window writes in the log and in the diagnostics: enough to follow what happened,
// and never the text of the document.

import { afterEach, expect, test } from "vitest";
import type { Backend } from "../backend/backend";
import type { Call } from "../wire/Call";
import type { Push } from "../wire/Push";
import type { Reply } from "../wire/Reply";
import type { WindowLine } from "../wire/WindowLine";
import { calls, isReportCall, watchBackend } from "./calls";
import { keyText } from "./input";
import { flush, lastLines, logTo, mode, note, report } from "./lines";
import { aloneText, documentLines } from "./page";
import { hidden, shapeOf } from "./shape";

const SECRET = "Zanzibarquium";

afterEach(() => {
  mode.debug = false;
  mode.text = false;
});

/** A backend that keeps the lines logged and answers with what `answer` says. */
function fakeBackend(lines: WindowLine[], answer: (call: Call) => Promise<Reply>): Backend & { push: (push: Push) => void } {
  const listeners: ((push: Push) => void)[] = [];
  return {
    call: async (call: Call) => {
      if (call.type !== "Diagnosis") return answer(call);
      if (call.value.type === "Log") lines.push(...call.value.value.lines);
      return { type: "Done" };
    },
    listen: (listener: (push: Push) => void) => {
      listeners.push(listener);
      return () => {};
    },
    push: (push: Push) => listeners.forEach((listener) => listener(push)),
  } as unknown as Backend & { push: (push: Push) => void };
}

const typing: Call = { type: "Input", value: { session: 3, input: { type: "Type", value: SECRET } } };

test("a message is described by its shape, without the text it holds", () => {
  const line = shapeOf(typing);
  expect(line).toMatch(/^Input \{session: 3, input: Type text\(13\)#[0-9a-f]{4}\}$/);
  expect(shapeOf({ type: "Key", value: { key: "Left", extend: false } })).toBe("Key {key: Left, extend: false}");
  // The key of a shared document is a secret, not a key of the keyboard.
  expect(shapeOf({ type: "Join", value: { key: SECRET } })).not.toContain(SECRET);
  expect(shapeOf([1, 2, 3, 4, 5, 6, 7])).toBe("[7 items]");
});

test("the text shows when the person asked for it", () => {
  mode.text = true;
  expect(shapeOf(typing)).toContain(SECRET);
});

test("two equal texts have one mark, and a short one has none", () => {
  expect(hidden(SECRET)).toBe(hidden(SECRET));
  expect(hidden(SECRET)).not.toBe(hidden("Zanzibarquiun"));
  expect(hidden("a")).toBe("text(1)");
});

test("a key typed is given by its kind, a shortcut whole", () => {
  const key = { key: "a", code: "KeyA", ctrlKey: false, metaKey: false, altKey: false, shiftKey: false, repeat: false, isComposing: false };
  expect(keyText(key)).toBe("a letter (Key…)");
  expect(keyText({ ...key, key: "7", code: "Digit7" })).toBe("a digit (Digit…)");
  expect(keyText({ ...key, ctrlKey: true })).toBe("Ctrl+a (KeyA)");
  // AltGr types a character: on Windows it holds Control and Alt.
  expect(keyText({ ...key, key: "@", code: "Digit0", ctrlKey: true, altKey: true })).toBe("Ctrl+Alt+a sign (Digit…)");
  expect(keyText({ ...key, key: "Dead", code: "BracketLeft" })).toBe("Dead (BracketLeft)");
  // A field the browser fills by itself: following the keys never makes a failure of its own.
  expect(keyText({ ...key, key: undefined, code: undefined } as unknown as KeyboardEvent)).toBe("no key (no code)");
});

test("a call that was not answered is reported, whatever the mode", async () => {
  const lines: WindowLine[] = [];
  const backend = watchBackend(fakeBackend(lines, () => Promise.reject(new Error("the program is gone"))));
  logTo(backend, "main");
  await expect(backend.call(typing)).rejects.toThrow("the program is gone");
  await flush();
  expect(lines).toContainEqual({ at: expect.any(Number), level: "Error", module: "calls", message: "Input was not answered: the program is gone" });
  expect(calls.last.at(-1)).toMatchObject({ name: "Input", failed: true });
});

test("in debug mode each call and its answer are lines, without the text", async () => {
  const lines: WindowLine[] = [];
  const backend = watchBackend(fakeBackend(lines, async () => ({ type: "Done" })));
  logTo(backend, "main");
  await backend.call(typing);
  await flush();
  expect(lines).toEqual([]);
  mode.debug = true;
  await backend.call(typing);
  await flush();
  expect(lines.map((line) => line.message)).toEqual([expect.stringContaining("Input {session: 3"), expect.stringMatching(/Input: Done in [\d.]+ ms/)]);
  expect(JSON.stringify(lines)).not.toContain(SECRET);
});

test("the calls of the diagnosis wait for no other", () => {
  expect(isReportCall({ type: "Diagnosis", value: { type: "State" } })).toBe(true);
  expect(isReportCall(typing)).toBe(false);
});

test("a document is described by its state, and a detail waits for the debug mode", () => {
  const lines = documentLines({
    pages: [undefined, undefined],
    revision: 7,
    modified: true,
    refused: null,
    diagnostics: [{ severity: "Error" }],
    shown: { selection: { type: "Text", value: { word: SECRET } } },
  });
  expect(lines[0]).toBe("document: 2 pages here, revision 7, not saved, 1 problems, 1 errors");
  expect(lines.join()).not.toContain(SECRET);
  const before = lastLines().length;
  note("Debug", "keys", "a detail");
  expect(lastLines().length).toBe(before);
});

test("without the program, the diagnostics are what the window knows, without what is quoted", () => {
  report("calls", `Save was not answered: no file "${SECRET}"`);
  const text = aloneText("the program is gone", ["window: main"]);
  expect(text).toContain("the program did not answer (the program is gone)");
  expect(text).toContain("window: main");
  expect(text).toContain("Save was not answered");
  expect(text).not.toContain(SECRET);
});
