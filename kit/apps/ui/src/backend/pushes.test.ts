import { expect, test } from "vitest";
import type { Push } from "../wire/Push";
import { Pushes } from "./pushes";

const push = (session: number) => ({ session, event: { type: "Saved" } }) as unknown as Push;

test("a push that comes while one listener follows another is not lost", async () => {
  let system: (push: Push) => void = () => {};
  let started = 0;
  const pushes = new Pushes(async (hear) => {
    started += 1;
    system = hear;
  });
  await pushes.heard;
  // As opening a document does: kept early, then heard by the document.
  const early: number[] = [];
  const later: number[] = [];
  const stopEarly = pushes.listen((one) => early.push(one.session));
  system(push(1));
  stopEarly();
  pushes.listen((one) => later.push(one.session));
  // Nothing was awaited: the system's own `listen` would not be in place yet.
  system(push(2));
  expect([early, later, started]).toEqual([[1], [2], 1]);
});

test("a window that cannot listen can still ask", async () => {
  const pushes = new Pushes(() => Promise.reject(new Error("refused by the test")));
  await expect(pushes.heard).resolves.toBeUndefined();
});
