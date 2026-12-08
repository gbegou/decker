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
}

export type Field =
  /** A yes or a no. */
  | (Common & { kind: "check" })
  /** A whole number between two bounds. */
  | (Common & { kind: "number"; min: number; max: number })
  /** A text; `hint` is shown while it is empty. */
  | (Common & { kind: "text"; hint?: keyof Words })
  /** One of a few values. */
  | (Common & { kind: "choice"; choices: { value: string | number; words: keyof Words }[] });

/** Fields under a title. */
export interface Group {
  title: keyof Words;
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

/** A copy of an object with another value at a path. The object is not changed. */
export function withValue<T>(object: T, path: string, value: unknown): T {
  const copy = structuredClone(object);
  const names = path.split(".");
  const last = names.pop()!;
  let inside = copy as Record<string, unknown>;
  for (const name of names) inside = inside[name] as Record<string, unknown>;
  inside[last] = value;
  return copy;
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
      { kind: "check", path: "page.two_sided", words: "layout.twoSided" },
      { kind: "check", path: "page.title_page", words: "layout.titlePage" },
      { kind: "check", path: "running.page_numbers", words: "layout.pageNumbers" },
      { kind: "text", path: "page.watermark", words: "layout.watermark", hint: "layout.watermarkHint" },
    ],
  },
  {
    title: "layout.text",
    fields: [
      { kind: "text", path: "text.font", words: "layout.font" },
      { kind: "text", path: "text.size", words: "layout.size", hint: "layout.sizeHint" },
      { kind: "check", path: "text.justify", words: "layout.justify" },
      { kind: "check", path: "text.hyphenate", words: "layout.hyphenate" },
      { kind: "check", path: "text.line_numbers", words: "layout.lineNumbers" },
    ],
  },
  {
    title: "layout.headings",
    fields: [
      { kind: "check", path: "headings.numbered", words: "layout.numbered" },
      { kind: "check", path: "headings.chapters", words: "layout.chapters" },
      { kind: "check", path: "numbering.equations_by_section", words: "layout.equationsBySection" },
      { kind: "check", path: "numbering.figures_by_section", words: "layout.figuresBySection" },
    ],
  },
  {
    title: "layout.more",
    fields: [
      { kind: "check", path: "captions.table_above", words: "layout.tableAbove" },
      { kind: "check", path: "notes.endnotes", words: "layout.endnotes" },
      { kind: "text", path: "citations.style", words: "layout.citations", hint: "layout.citationsHint" },
    ],
  },
];

/** The paper of a layout among those offered; `null` when it is another size. */
export function paperOf(layout: Layout): number | null {
  const found = PAPERS.findIndex((paper) => paper.width === layout.page.width && paper.height === layout.page.height);
  return found < 0 ? null : found;
}
