import { expect, test } from "vitest";
import { en } from "../words/en";
import type { Layout } from "../wire/Layout";
import { LAYOUT, paperOf, valueAt, withChapterSize, withValue } from "./fields";

test("a value is read and replaced at a path, and the object given is left as it was", () => {
  const layout = { text: { justify: true, size: "10pt" }, page: { columns: 1 } };
  expect(valueAt(layout, "text.size")).toBe("10pt");
  expect(valueAt(layout, "text.nothing.here")).toBeUndefined();

  const changed = withValue(layout, "page.columns", 2);
  expect(changed.page.columns).toBe(2);
  expect(changed.text).toEqual(layout.text);
  expect(layout.page.columns).toBe(1);
});

test("every field of the layout panel has its words", () => {
  for (const group of LAYOUT) {
    expect(en[group.title]).toBeDefined();
    for (const field of group.fields) expect(en[field.words], field.path).toBeDefined();
  }
});

test("what a heading looks like is not among the numbers, and no option is offered twice", () => {
  const paths = (title: string): string[] => LAYOUT.find((group) => group.title === title)?.fields.map((field) => field.path) ?? [];
  expect(paths("layout.headings")).toContain("headings.font");
  expect(paths("layout.headings")).not.toContain("headings.numbering");
  expect(paths("layout.numbering")).toContain("headings.numbering");
  expect(paths("layout.numbering")).not.toContain("headings.font");
  const all = LAYOUT.flatMap((group) => group.fields.map((field) => field.path));
  expect(new Set(all).size).toBe(all.length);
});

test("titles that become those of chapters grow, unless somebody chose their size", () => {
  const layout = (chapters: boolean, size: string) => ({ headings: { chapters, sizes: [size, "12pt", "11pt"] } }) as unknown as Layout;
  const size = (before: Layout, changed: Layout) => withChapterSize(before, changed).headings.sizes[0];
  expect(size(layout(false, "14pt"), layout(true, "14pt"))).toBe("20pt");
  expect(size(layout(false, "24pt"), layout(true, "24pt"))).toBe("24pt");
  expect(size(layout(false, "5mm"), layout(true, "5mm"))).toBe("5mm");
  // Made smaller afterwards, it stays so.
  expect(size(layout(true, "20pt"), layout(true, "14pt"))).toBe("14pt");
  expect(size(layout(false, "14pt"), layout(false, "14pt"))).toBe("14pt");
});

test("a paper is known in whatever unit its size is written", () => {
  const of = (width: string, height: string) => paperOf({ page: { width, height } } as Layout);
  expect(of("612pt", "792pt")).toBe(of("8.5in", "11in"));
  expect(of("21cm", "297mm")).toBe(0);
  expect(of("6in", "9in")).toBe(null);
  expect(of("auto", "auto")).toBe(null);
});

test("a field that needs another names a yes or a no of the panel, which comes before it", () => {
  const all = LAYOUT.flatMap((group) => group.fields);
  const needing = all.filter((field) => field.needs);
  expect(needing.map((field) => field.path)).toContain("running.left_header.left");
  for (const field of needing) {
    const needed = all.findIndex((other) => other.kind === "check" && other.path === field.needs);
    expect(needed, field.path).toBeGreaterThanOrEqual(0);
    expect(needed).toBeLessThan(all.indexOf(field));
  }
});
