// Panels made from a description.
//
// A panel of options (those of the layout) is not written field by field: it is a
// list of *fields*, each saying which value of an object it shows, how (a check box, a
// number, a choice…) and under which words. `parts/inspect/Fields.svelte` draws any
// such list. To add an option to a panel, add a line to its list.

import type { Layout } from "../wire/Layout";
import type { Words } from "../words/en";

/** What every field says. */
interface Common {
  /** Where the value is in the object: the names of the fields down to it, with dots
      (`text.justify`). */
  path: string;
  /** The name of the field in the words table. */
  words: keyof Words;
  /** The yes or no, or the length, without which the field does nothing: it shows only when that is ticked, or not 0. */
  needs?: string;
}

export type Field =
  /** A yes or a no. */
  | (Common & { kind: "check" })
  /** A whole number between two bounds. */
  | (Common & { kind: "number"; min: number; max: number })
  /**
   * A number with decimals (a length in points, an angle). `nullable`: an empty field
   * stands for `null` ("the theme's"). `digits`: how many decimals are kept and shown, 2 when not said.
   */
  | (Common & { kind: "decimal"; min?: number; max?: number; nullable?: boolean; digits?: number })
  /**
   * A text; `hint` is shown while it is empty. `nullable`: an empty field stands for
   * `null` rather than an empty text. `short`: a length or a word, two of them on a line.
   */
  | (Common & { kind: "text"; hint?: keyof Words; nullable?: boolean; short?: boolean })
  /**
   * The name of a font: a text, with the fonts there are offered as it is typed (see
   * `fonts.svelte.ts`). Any other name can be typed: the document may be meant for a
   * computer that has it. `math`: a font for formulas.
   */
  | (Common & { kind: "font"; hint?: keyof Words; nullable?: boolean; math?: boolean })
  /** Several lines of code (Typst markup, a formula), in a box of `rows` lines, kept as typed. */
  | (Common & { kind: "code"; rows: number })
  /** One of a few values; `null` may be one of them ("none"). */
  | (Common & { kind: "choice"; choices: { value: string | number | boolean | null; words: keyof Words }[] })
  /** A color (`Paint`: one of its own or one of the theme's), or none (`null`): a box to tick, and
      the color. `own`: a color the theme itself gives, which cannot be another of the theme's. `blends`: it can
      be a gradient; `clears`: it can be seen through. */
  | (Common & { kind: "color"; own?: boolean; blends?: boolean; clears?: boolean })
  /** The palette of a theme: a few colors, added and taken away at the end. */
  | (Common & { kind: "palette" })
  /** A line (`Stroke`: a color, a width, how it is dashed), or none (`null`). */
  | (Common & { kind: "stroke" });

/** Fields under a title. */
export interface Group {
  title: keyof Words;
  /** Whether the names of its fields ("Left") need the title to be understood away from the panel. */
  said?: boolean;
  fields: Field[];
}

/** The value at a path of an object; `undefined` when there is no such path. */
export function valueAt(object: unknown, path: string): unknown {
  let value = object;
  for (const name of path.split(".")) {
    if (typeof value !== "object" || value === null) return undefined;
    value = (value as Record<string, unknown>)[name];
  }
  return value;
}

/** Whether a field does something in an object, and so shows: what it needs is ticked, or a length that is not 0. */
export function isOffered(field: Field, object: unknown): boolean {
  if (!field.needs) return true;
  const needed = valueAt(object, field.needs);
  return typeof needed === "string" ? !/^\s*(0*\.?0*\s*[a-z]*)$/i.test(needed) : needed === true;
}

/** A copy of an object with another value at a path, made where it is not there yet. The object is not changed. */
export function withValue<T>(object: T, path: string, value: unknown): T {
  const copy = structuredClone(object);
  const names = path.split(".");
  const last = names.pop()!;
  let inside = copy as Record<string, unknown>;
  for (const name of names) inside = (inside[name] ??= {}) as Record<string, unknown>;
  inside[last] = value;
  return copy;
}

/** The size the title of a chapter takes when it was that of a section, and under which it does. */
const CHAPTER_SIZE = { points: 20, under: 16 };

/**
 * A layout just changed in the panel, with larger titles when its headings became chapters: a
 * title alone at the top of a page is lost at the size of a section. The field of the size shows
 * it, to be changed like any other. A size given in another unit than points is somebody's choice.
 */
export function withChapterSize(before: Layout, changed: Layout): Layout {
  const points = Number(/^([\d.]+)pt$/.exec(changed.headings.sizes[0])?.[1]);
  const small = points < CHAPTER_SIZE.under;
  if (before.headings.chapters || !changed.headings.chapters || !small) return changed;
  return withValue(changed, "headings.sizes.0", `${CHAPTER_SIZE.points}pt`);
}

/** A color as its red, green and blue parts, from 0 to 255. */
export interface Rgb {
  red: number;
  green: number;
  blue: number;
}

/** A color written as a color field of a web page writes it: `#0b6e99`. */
export function hexOf(color: Rgb): string {
  const part = (value: number) => Math.round(Math.min(Math.max(value, 0), 255)).toString(16).padStart(2, "0");
  return `#${part(color.red)}${part(color.green)}${part(color.blue)}`;
}

/** A color from its form `#0b6e99`; `null` when the text is not one. */
export function colorOf(hex: string): Rgb | null {
  const found = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(hex.trim());
  if (!found) return null;
  return { red: parseInt(found[1]!, 16), green: parseInt(found[2]!, 16), blue: parseInt(found[3]!, 16) };
}

/** The color a color field starts with when the person ticks it: a mid gray. */
export const GREY: Rgb = { red: 128, green: 128, blue: 128 };

/**
 * The number a decimal field gives: what was typed, kept between its bounds and
 * rounded to its `digits` (a hundredth when it says none); `null` for an empty field that may be empty, and
 * `undefined` for something that is no number (the field is left as it was).
 */
export function decimalOf(typed: string, field: { min?: number; max?: number; nullable?: boolean; digits?: number }): number | null | undefined {
  if (typed.trim() === "") return field.nullable ? null : undefined;
  const value = Number(typed);
  if (!Number.isFinite(value)) return undefined;
  const kept = Math.min(Math.max(value, field.min ?? -Infinity), field.max ?? Infinity);
  return roundedTo(kept, field.digits);
}

/** A number with this many decimals at most. */
export function roundedTo(value: number, digits = 2): number {
  return Math.round(value * 10 ** digits) / 10 ** digits;
}

/** The sizes of paper offered, as the width and the height of a page. */
export const PAPERS: { words: keyof Words; width: string; height: string }[] = [
  { words: "layout.a4", width: "210mm", height: "297mm" },
  { words: "layout.letter", width: "8.5in", height: "11in" },
  { words: "layout.a5", width: "148mm", height: "210mm" },
  { words: "layout.b5", width: "176mm", height: "250mm" },
];

/** The options of the layout that have a field in the panel of the document. */
export const LAYOUT: Group[] = [
  {
    title: "layout.page",
    fields: [
      {
        kind: "choice",
        path: "page.columns",
        words: "layout.columns",
        choices: [
          { value: 1, words: "layout.oneColumn" },
          { value: 2, words: "layout.twoColumns" },
        ],
      },
      { kind: "text", path: "page.margins.top", words: "layout.marginTop", hint: "layout.lengthHint", short: true },
      { kind: "text", path: "page.margins.bottom", words: "layout.marginBottom", hint: "layout.lengthHint", short: true },
      { kind: "text", path: "page.margins.left", words: "layout.marginLeft", hint: "layout.lengthHint", short: true },
      { kind: "text", path: "page.margins.right", words: "layout.marginRight", hint: "layout.lengthHint", short: true },
      { kind: "text", path: "page.gutter", words: "layout.gutter", hint: "layout.lengthHint", short: true },
      { kind: "check", path: "page.two_sided", words: "layout.twoSided" },
      { kind: "check", path: "page.title_page", words: "layout.titlePage" },
      { kind: "check", path: "page.letter", words: "layout.asLetter" },
      { kind: "check", path: "running.page_numbers", words: "layout.pageNumbers" },
      { kind: "text", path: "page.watermark", words: "layout.watermark", hint: "layout.watermarkHint" },
    ],
  },
  {
    title: "layout.text",
    fields: [
      { kind: "font", path: "text.font", words: "layout.font", hint: "layout.automatic" },
      { kind: "font", path: "text.math_font", words: "layout.mathFont", hint: "layout.automatic", math: true },
      { kind: "text", path: "text.size", words: "layout.size", hint: "layout.sizeHint", short: true },
      // The space between two lines, not from one to the next: 0.65 is usual, and journals set 0.526. The limits are
      // those of a file (`limits.rs` of decker-layout).
      { kind: "decimal", path: "text.leading", words: "layout.leading", min: 0, max: 10, digits: 3 },
      { kind: "text", path: "text.indent", words: "layout.indent", hint: "layout.lengthHint", short: true },
      {
        kind: "choice",
        path: "text.indent_first",
        words: "layout.indentFirst",
        needs: "text.indent",
        choices: [
          { value: "auto", words: "layout.indentFirstAuto" },
          { value: "always", words: "layout.indentFirstAlways" },
          { value: "never", words: "layout.indentFirstNever" },
        ],
      },
      { kind: "check", path: "text.justify", words: "layout.justify" },
      { kind: "check", path: "text.hyphenate", words: "layout.hyphenate" },
      { kind: "check", path: "text.line_numbers", words: "layout.lineNumbers" },
    ],
  },
  {
    title: "layout.running",
    fields: [
      { kind: "text", path: "running.header.left", words: "layout.headerLeft", hint: "layout.runningHint" },
      { kind: "text", path: "running.header.center", words: "layout.headerCenter", hint: "layout.runningHint" },
      { kind: "text", path: "running.header.right", words: "layout.headerRight", hint: "layout.runningHint" },
      { kind: "check", path: "running.header_italic", words: "layout.headerItalic" },
      { kind: "check", path: "running.header_rule", words: "layout.headerRule" },
      { kind: "check", path: "running.first_page_header", words: "layout.firstPageHeader" },
      { kind: "text", path: "running.footer.left", words: "layout.footerLeft", hint: "layout.runningHint" },
      { kind: "text", path: "running.footer.center", words: "layout.footerCenter", hint: "layout.runningHint" },
      { kind: "text", path: "running.footer.right", words: "layout.footerRight", hint: "layout.runningHint" },
    ],
  },
  {
    title: "layout.leftPages",
    said: true,
    fields: [
      { kind: "text", path: "running.left_header.left", words: "layout.leftHeaderLeft", hint: "layout.runningHint", needs: "page.two_sided" },
      { kind: "text", path: "running.left_header.center", words: "layout.leftHeaderCenter", hint: "layout.runningHint", needs: "page.two_sided" },
      { kind: "text", path: "running.left_header.right", words: "layout.leftHeaderRight", hint: "layout.runningHint", needs: "page.two_sided" },
    ],
  },
  {
    title: "layout.headings",
    fields: [
      { kind: "font", path: "headings.font", words: "layout.headingFont", hint: "layout.automatic" },
      { kind: "text", path: "headings.sizes.0", words: "layout.headingSize1", hint: "layout.sizeHint", short: true },
      { kind: "text", path: "headings.sizes.1", words: "layout.headingSize2", hint: "layout.sizeHint", short: true },
      { kind: "text", path: "headings.sizes.2", words: "layout.headingSize3", hint: "layout.sizeHint", short: true },
      { kind: "check", path: "headings.bold", words: "layout.headingBold" },
      { kind: "text", path: "headings.above", words: "layout.headingAbove", hint: "layout.lengthHint", short: true },
      { kind: "text", path: "headings.below", words: "layout.headingBelow", hint: "layout.lengthHint", short: true },
      { kind: "check", path: "headings.chapters", words: "layout.chapters" },
      { kind: "check", path: "headings.keep_figure", words: "layout.keepFigure" },
    ],
  },
  {
    title: "layout.numbering",
    fields: [
      { kind: "check", path: "headings.numbered", words: "layout.numbered" },
      { kind: "text", path: "headings.numbering", words: "layout.headingNumbering", hint: "layout.patternHint" },
      { kind: "check", path: "headings.own_number_only", words: "layout.ownNumberOnly" },
      { kind: "check", path: "numbering.equations_by_section", words: "layout.equationsBySection" },
      { kind: "check", path: "numbering.figures_by_section", words: "layout.figuresBySection" },
      { kind: "check", path: "numbering.roman_tables", words: "layout.romanTables" },
      { kind: "check", path: "numbering.equations_left", words: "layout.equationsLeft" },
      { kind: "check", path: "numbering.roman_front_matter", words: "layout.romanFrontMatter" },
      { kind: "text", path: "lists.numbering", words: "layout.listNumbering", hint: "layout.patternHint" },
      { kind: "text", path: "notes.numbering", words: "layout.noteNumbering", hint: "layout.patternHint" },
    ],
  },
  {
    title: "layout.captions",
    fields: [
      { kind: "text", path: "captions.figure_name", words: "layout.figureName", hint: "layout.automatic", short: true },
      { kind: "text", path: "captions.table_name", words: "layout.tableName", hint: "layout.automatic", short: true },
      {
        kind: "choice",
        path: "captions.name_style",
        words: "layout.nameStyle",
        choices: [
          { value: "plain", words: "layout.nameStylePlain" },
          { value: "bold", words: "layout.nameStyleBold" },
          { value: "small-caps", words: "layout.nameStyleSmallCaps" },
        ],
      },
      { kind: "decimal", path: "captions.panel_size", words: "layout.panelSize", min: 0.5, max: 1.5 },
      { kind: "check", path: "captions.table_above", words: "layout.tableAbove" },
      { kind: "check", path: "tables.grid", words: "layout.tableGrid" },
      { kind: "check", path: "figures.top", words: "layout.figuresTop" },
      { kind: "check", path: "figures.bottom", words: "layout.figuresBottom" },
    ],
  },
  {
    title: "layout.more",
    fields: [
      { kind: "check", path: "notes.endnotes", words: "layout.endnotes" },
      { kind: "check", path: "symbols.links", words: "layout.symbolLinks" },
      {
        kind: "choice",
        path: "symbols.order",
        words: "layout.listOrder",
        choices: [
          { value: "listed", words: "layout.listOrderListed" },
          { value: "alphabetical", words: "layout.listOrderAlphabetical" },
          { value: "first-use", words: "layout.listOrderFirstUse" },
        ],
      },
      { kind: "text", path: "symbols.title", words: "layout.symbolsTitle", hint: "layout.automatic", short: true },
      { kind: "text", path: "citations.style", words: "layout.citations", hint: "layout.citationsHint" },
    ],
  },
];

/** The points in each unit a length is written in. */
const POINTS: Record<string, number> = { pt: 1, in: 72, mm: 72 / 25.4, cm: 72 / 2.54 };

/** A length as it is written ("8.5in", "612pt"), in points; `NaN` when it is written in another way. */
function points(length: string): number {
  const [, number, unit] = /^([\d.]+)(pt|in|mm|cm)$/.exec(length.trim()) ?? [];
  return Number(number) * (POINTS[unit ?? ""] ?? NaN);
}

/**
 * The paper of a layout among those offered, in whatever unit its sizes are written ("612pt" is
 * the width of US Letter); `null` when it is another size.
 */
export function paperOf(layout: Layout): number | null {
  const same = (one: string, other: string) => Math.abs(points(one) - points(other)) < 0.5;
  const found = PAPERS.findIndex((paper) => same(paper.width, layout.page.width) && same(paper.height, layout.page.height));
  return found < 0 ? null : found;
}
