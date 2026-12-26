import { expect, test } from "vitest";
import { cropField, cropWith, pictureOf } from "./figures";

test("a crop is made edge by edge, and one that cuts nothing is none", () => {
  const cut = cropWith(null, "left", "12");
  expect(cut).toEqual({ left: 12, bottom: 0, right: 0, top: 0 });
  expect(cropWith(cut, "top", "3.5")).toEqual({ left: 12, bottom: 0, right: 0, top: 3.5 });
  // An empty field, or a negative number, cuts nothing.
  expect(cropWith(cut, "left", "")).toBeNull();
  expect(cropWith(cut, "left", "-4")).toBeNull();
  expect(cropField(cut, "left")).toBe("12");
  expect(cropField(cut, "right")).toBe("");
  expect(cropField(null, "top")).toBe("");
});

test("a new panel shows its picture and nothing else", () => {
  expect(pictureOf("figures/b.png")).toEqual({ source: "figures/b.png", caption: [], label: null, alt: "", crop: null, credit: "Hidden" });
});
