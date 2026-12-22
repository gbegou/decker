import { expect, test } from "vitest";
import { cutTo, percentOf } from "./crop";

const natural = { width: 400, height: 200 };

test("a cut in percent is kept in points of the picture", () => {
  const crop = cutTo(null, "left", 25, natural);
  expect(crop).toEqual({ left: 100, bottom: 0, right: 0, top: 0 });
  expect(percentOf(crop, "left", natural)).toBe(25);
  expect(percentOf(cutTo(crop, "top", 12.5, natural), "top", natural)).toBe(12.5);
  expect(percentOf(null, "right", natural)).toBe(0);
});

test("something of the picture is always left", () => {
  const crop = cutTo(cutTo(null, "left", 60, natural), "right", 80, natural);
  expect(percentOf(crop, "right", natural)).toBe(35);
  expect(cutTo(null, "top", -5, natural).top).toBe(0);
});
