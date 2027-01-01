import { expect, test } from "vitest";
import { finished, lateBy, movedTo, plannedBefore, rehearsing } from "./rehearsal";

test("the time on each slide is counted as the rehearsal moves on, back and forth", () => {
  let rehearsal = rehearsing(0, 1);
  rehearsal = movedTo(rehearsal, 60_000, 2);
  // A click on the same slide changes nothing.
  expect(movedTo(rehearsal, 70_000, 2)).toBe(rehearsal);
  rehearsal = movedTo(rehearsal, 90_000, 1);
  rehearsal = movedTo(rehearsal, 100_000, 3);
  expect(finished(rehearsal, 130_000)).toEqual([70_000, 30_000, 30_000]);
});

test("the talk is compared with the rehearsal on reaching a slide", () => {
  const times = [60_000, 120_000, 30_000];
  expect(plannedBefore(times, 1)).toBe(0);
  expect(plannedBefore(times, 3)).toBe(180_000);
  expect(lateBy(times, 3, 230_000)).toBe(20_000);
  // On time while the slide lasts what it did: nobody is late at the start.
  expect(lateBy(times, 1, 0)).toBe(0);
  expect(lateBy(times, 3, 200_000)).toBe(0);
  expect(lateBy(times, 2, 30_000)).toBe(-30_000);
});
