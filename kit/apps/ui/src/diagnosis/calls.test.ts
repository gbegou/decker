import { expect, test, vi } from "vitest";
import type { Backend } from "../backend/backend";
import type { Push } from "../wire/Push";
import { calls, watchBackend } from "./calls";

/** A backend that answers at once, and lets the test push what it wants. */
function silent(): { backend: Backend; push: (type: string) => void } {
  const listeners: ((push: Push) => void)[] = [];
  const backend = {
    call: async () => ({ type: "Done" }),
    listen: (listener: (push: Push) => void) => (listeners.push(listener), () => {}),
  } as unknown as Backend;
  const push = (type: string) => listeners.forEach((hear) => hear({ session: 1, event: { type } } as unknown as Push));
  return { backend, push };
}

test("the time of an edit is not counted from a click made long before", async () => {
  vi.useFakeTimers({ toFake: ["performance"] });
  const { backend, push } = silent();
  const watched = watchBackend(backend);
  const add = vi.spyOn(calls.edits, "add");
  const input = () => watched.call({ type: "Input", value: { session: 1, input: { type: "Type", value: "a" } } });

  // A click: the selection moves, no page changes.
  await input();
  push("Shown");
  vi.advanceTimersByTime(700);
  await input();
  vi.advanceTimersByTime(20);
  push("Echo");
  push("Shown");
  expect(add.mock.calls).toEqual([[20]]);

  // A key pressed before the selection of the last page came is still counted.
  await input();
  push("Delta");
  await input();
  vi.advanceTimersByTime(5);
  push("Shown");
  push("Delta");
  expect(add.mock.calls.at(-1)).toEqual([5]);
  vi.useRealTimers();
});
