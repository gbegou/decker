// A save asked while a macro runs.

import { expect, test } from "vitest";
import { RunningMacro } from "./runningMacro.svelte";

test("a save waits for the end of the macro, and is done once", () => {
  let saves = 0;
  const running = new RunningMacro(() => (saves += 1));
  running.save();
  expect(saves).toBe(1);
  running.follow({ type: "Started", value: { name: "Totals" } } as never);
  running.save();
  running.save();
  expect([saves, running.saveWaits, running.now?.name]).toEqual([1, true, "Totals"]);
  running.follow({ type: "Finished", value: {} } as never);
  expect([saves, running.saveWaits, running.now]).toEqual([2, false, null]);
  running.follow({ type: "Started", value: { name: "Totals" } } as never);
  running.follow({ type: "Finished", value: {} } as never);
  expect(saves).toBe(2);
});
