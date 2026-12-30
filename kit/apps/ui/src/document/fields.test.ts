import { expect, test } from "vitest";
import { en } from "../words/en";
import type { Layout } from "../wire/Layout";
import { decimalOf, isOffered, LAYOUT, paperOf, valueAt, withChapterSize, withValue } from "./fields";

/** The templates and the journals decker comes with, by their files. */
const TEMPLATES: Record<string, string> = import.meta.glob("../../../../crates/decker-layout/{layouts,journals}/*.toml", {
  query: "?raw",
  import: "default",
  eager: true,
});

/** The numbers, words and yes or no a TOML file sets on lines of their own, by their path; what is a list or a table is left out. */
function settingsOf(toml: string): Map<string, unknown> {
  const settings = new Map<string, unknown>();
  let table = "";
  for (const line of toml.split(/\r?\n/)) {
    table = /^\[([\w.]+)\]/.exec(line)?.[1] ?? table;
    const [, key, value] = /^(\w+) = ("[^"]*"|[-\d.]+|true|false)\s*(?:#.*)?$/.exec(line) ?? [];
    if (key && value) settings.set(`${table}.${key}`, JSON.parse(value));
  }
  return settings;
}

test("what a template sets can be typed back in its field, or chosen", () => {
  expect(Object.keys(TEMPLATES).length).toBeGreaterThan(30);
  const fields = new Map(LAYOUT.flatMap((group) => group.fields.map((field) => [field.path, field] as const)));
  let checked = 0;
  const templates: [string, Map<string, unknown>][] = Object.entries(TEMPLATES).map(([file, toml]) => [file, settingsOf(toml)]);
  // That of the A4 article is written in the Rust code.
  templates.push(["A4 article", new Map([["text.leading", 0.65]])]);
  for (const [file, settings] of templates) {
    for (const [path, value] of settings) {
      const field = fields.get(path);
      if (field?.kind === "decimal" || field?.kind === "number") expect(decimalOf(String(value), field), `${file}: ${path}`).toBe(value);
      else if (field?.kind === "choice") expect(field.choices.map((choice) => choice.value), `${file}: ${path}`).toContain(value);
      else continue;
      checked += 1;
    }
  }
  expect(checked).toBeGreaterThan(25);
});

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

test("a field that needs another names a yes or a no or a length of the panel, which comes before it", () => {
  const all = LAYOUT.flatMap((group) => group.fields);
  const needing = all.filter((field) => field.needs);
  expect(needing.map((field) => field.path)).toContain("running.left_header.left");
  for (const field of needing) {
    const needed = all.findIndex((other) => ["check", "text"].includes(other.kind) && other.path === field.needs);
    expect(needed, field.path).toBeGreaterThanOrEqual(0);
    expect(needed).toBeLessThan(all.indexOf(field));
  }
});

test("a field shows when what it needs is ticked, or is a length that is not 0", () => {
  const field = (path: string) => LAYOUT.flatMap((group) => group.fields).find((field) => field.path === path)!;
  const indented = (indent: string) => isOffered(field("text.indent_first"), { text: { indent } });
  expect(["0pt", "0", "", " 0.0em", "0cm"].map(indented)).toEqual([false, false, false, false, false]);
  expect(["1em", "0.5cm", "10pt", ".5em"].map(indented)).toEqual([true, true, true, true]);
  const left = (two_sided: boolean) => isOffered(field("running.left_header.left"), { page: { two_sided } });
  expect([left(true), left(false)]).toEqual([true, false]);
});
