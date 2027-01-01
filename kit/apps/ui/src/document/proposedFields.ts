// What a review panel says of the fields a proposal would change: their names, in the words of the panel
// where a person changes them, and their values.

import type { Name } from "../words/en";
import { nameOfKind } from "../words/kindNames";
import { say } from "../words/words";
import type { ProposedField } from "../wire/ProposedField";
import { kindField } from "./captionFields";
import { LAYOUT } from "./fields";

/** A value in words, or as the colors it is. */
export type Shown = { words: string } | { colors: string[] };

/** A field that would change, as the panel shows it. */
export type ShownChange = { name: string; before: Shown; to: Shown };

/** The options of the layout of a document that the panel of the layout sets in another way, or not at all. */
const OPTIONS: Record<string, Name> = {
  base: "layout.base",
  "headings.sizes": "review.headingSizes",
  "output.pdf_standard": "pdf.standard",
  "page.height": "review.pageHeight",
  "page.width": "review.pageWidth",
  "text.paragraph_spacing": "review.paragraphSpacing",
};

/** Whether a value is a color written `#rrggbb`. */
const isHex = (value: unknown): value is string => typeof value === "string" && /^#[0-9a-f]{6}$/i.test(value);

/** One thing of a list in words: a number with one decimal, an object by its name. */
function short(one: unknown): string {
  if (typeof one === "number") return String(Math.round(one * 10) / 10);
  if (typeof one === "object" && one !== null && "name" in one) return String(one.name);
  return typeof one === "object" ? JSON.stringify(one) : String(one);
}

/** A value as the panel shows it. */
export function shown(value: unknown): Shown {
  if (value === null || value === undefined || value === "") return { words: say("review.notSet") };
  if (isHex(value)) return { colors: [value] };
  if (typeof value === "boolean") return { words: say(value ? "review.on" : "review.off") };
  if (Array.isArray(value)) {
    if (value.length > 0 && value.every(isHex)) return { colors: value };
    return { words: value.length > 0 ? value.map(short).join(", ") : say("review.notSet") };
  }
  return { words: typeof value === "object" ? JSON.stringify(value) : String(value) };
}

/** The name of an option of the layout of a document. One that has no field shows as it is in the file. */
function optionName(path: string[]): string {
  const key = path.join(".");
  if (Object.hasOwn(OPTIONS, key)) return say(OPTIONS[key]!);
  const own = kindField(key);
  if (own) return say("review.fieldOf", { group: say(own.group.title as Name), field: `${nameOfKind(own.kind)}, ${say(own.field.words as Name)}` });
  for (const group of LAYOUT) {
    const field = group.fields.find((one) => one.path === key);
    if (!field) continue;
    const name = say(field.words as Name);
    return group.said ? say("review.fieldOf", { group: say(group.title as Name), field: name }) : name;
  }
  return key;
}

/** The options of the layout of a document that would change, in words. */
export function layoutInWords(changes: ProposedField[]): ShownChange[] {
  return changes.map(({ path, before, to }) => ({ name: optionName(path), before: shown(before), to: shown(to) }));
}
