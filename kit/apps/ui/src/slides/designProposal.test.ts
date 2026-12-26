import { expect, test } from "vitest";
import type { Presentation } from "../wire/Presentation";
import { changesInWords, headInWords, looksOther, slidesUsing } from "./designProposal";

test("the fields are named as in the panel of the design, with their values", () => {
  const changes = changesInWords([
    { path: ["style", "accent"], before: "#0b6e99", to: "#7a1f2b" },
    { path: ["placeholders", "title", "size"], before: null, to: 40 },
    { path: ["placeholders", "title", "color"], before: "accent", to: "accent+40" },
    { path: ["hide_theme_elements"], before: false, to: true },
    { path: ["style", "palette"], before: ["#111111", "#222222"], to: null },
    { path: ["placeholders"], before: [{ name: "title" }, { name: "body" }], to: [{ name: "title" }] },
    { path: ["later"], before: 1, to: 2 },
  ]);
  expect(changes.slice(0, 3)).toEqual([
    { name: "Accent color", before: { colors: ["#0b6e99"] }, to: { colors: ["#7a1f2b"] } },
    { name: "title: Text size (pt)", before: { words: "not set" }, to: { words: "40" } },
    { name: "title: Text color", before: { words: "Theme accent" }, to: { words: "accent+40" } },
  ]);
  expect(changes[3]!.to).toEqual({ words: "on" });
  expect(changes[4]!.before).toEqual({ colors: ["#111111", "#222222"] });
  expect(changes[5]!.before).toEqual({ words: "title, body" });
  expect(changes[6]!.name).toBe("later");
});

test("the slides that use a design are found through its layouts, the one looked at first", () => {
  const slides = ["Own", "Content", "Content", null].map((layout, rank) => ({ id: rank + 1, attrs: { layout } }));
  const model = { themes: [{ name: "Ocean" }], layouts: [{ name: "Content", theme: "Ocean" }, { name: "Own", theme: null }], slides } as unknown as Presentation;
  expect(slidesUsing(model, "Ocean", 3)).toEqual([3, 2]);
  expect(slidesUsing(model, "Ocean", 1)).toEqual([2, 3]);
  expect(slidesUsing(model, "Own", 4)).toEqual([1]);
  expect(slidesUsing(model, "Nobody", 1)).toEqual([]);
});

test("a page looks other when more than the labels of its texts changed", () => {
  expect(looksOther('<g data-typst-label="decker-t-1" fill="red"/>', '<g data-typst-label="decker-t-2" fill="red"/>')).toBe(false);
  expect(looksOther('<g fill="red"/>', '<g fill="blue"/>')).toBe(true);
});

test("the fields of the title block are named as in its panel", () => {
  const changes = headInWords([
    { path: ["title"], before: "Tides", to: "Spring tides" },
    { path: ["authors", "Ana Reyes", "email"], before: null, to: "ana@example.org" },
    { path: ["width"], before: 960, to: 720 },
    { path: ["file", "subject"], before: null, to: "Quokka" },
  ]);
  expect(changes[0]).toEqual({ name: "Title", before: { words: "Tides" }, to: { words: "Spring tides" } });
  expect(changes.map((one) => one.name).slice(1)).toEqual(["Ana Reyes: Author email", "Slide width (pt)", "file.subject"]);
});
