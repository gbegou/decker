// What the review panel says of a proposal about a layout or a theme: the fields that would change, in
// the words of the panel of the design, and the slides that can show it.

import type { DesignChange } from "../wire/DesignChange";
import type { Presentation } from "../wire/Presentation";
import type { SlideId } from "../wire/SlideId";
import { ROLES } from "./colors";
import type { Name } from "../words/en";
import { say } from "../words/words";

/** The names of the fields, by the ones they have in the file. One that is not here shows as it is there. */
const FIELDS: Record<string, Name> = {
  accent: "inspect.accent",
  align: "inspect.align",
  background: "inspect.background",
  bold: "placeholder.bold",
  bullets: "placeholder.bullets",
  color: "inspect.textColor",
  font: "inspect.font",
  hide_theme_elements: "design.hideTheme",
  palette: "inspect.palette",
  placeholders: "placeholder.heading",
  prefix: "placeholder.prefix",
  quiet: "inspect.quiet",
  rect: "inspect.place",
  size: "inspect.textSize",
  vertical: "inspect.vertical",
};

/** A value in words, or as the colors it is. */
export type Shown = { words: string } | { colors: string[] };

/** A field that would change, as the panel shows it. */
export type ShownChange = { name: string; before: Shown; to: Shown };

/** The name of a field: "Accent color"; "title: Text size" for one of a placeholder. */
function nameOf(path: string[]): string {
  const last = path.at(-1) ?? "";
  const words = Object.hasOwn(FIELDS, last) ? say(FIELDS[last]!) : last;
  return path[0] === "placeholders" && path.length > 1 ? `${path[1]}: ${words}` : words;
}

/** Whether a value is a color written `#rrggbb`. */
const isHex = (value: unknown): value is string => typeof value === "string" && /^#[0-9a-f]{6}$/i.test(value);

/** A value as the panel shows it. A list of placeholders is told by their names. */
function shown(value: unknown): Shown {
  if (value === null || value === undefined) return { words: say("review.notSet") };
  if (isHex(value)) return { colors: [value] };
  if (typeof value === "boolean") return { words: say(value ? "review.on" : "review.off") };
  if (Array.isArray(value)) {
    if (value.length > 0 && value.every(isHex)) return { colors: value };
    const each = value.map((one) => (typeof one === "number" ? Math.round(one * 10) / 10 : typeof one === "object" ? one?.name : one));
    return { words: each.join(", ") };
  }
  const role = ROLES.find((one) => one === value);
  return { words: role ? say(`color.${role}`) : String(value) };
}

/** The fields that would change, in words. */
export function changesInWords(changes: DesignChange[]): ShownChange[] {
  return changes.map(({ path, before, to }) => ({ name: nameOf(path), before: shown(before), to: shown(to) }));
}

/** The slides that use a design, the one the person looks at first. */
export function slidesUsing(model: Presentation, name: string, looking: SlideId | null): SlideId[] {
  const theme = model.themes.some((one) => one.name === name);
  const layouts = model.layouts.filter((one) => one.name === name || (theme && one.theme === name)).map((one) => one.name);
  const using = model.slides.filter(({ attrs: { layout } }) => layout !== null && (layout === name || layouts.includes(layout)));
  return using.map((slide) => slide.id).sort((one, other) => Number(other === looking) - Number(one === looking));
}

/**
 * Whether two drawings of a page look different. The labels that number the texts of the presentation do not
 * count: they change with what other slides hold.
 */
export function looksOther(one: string, other: string): boolean {
  const seen = (svg: string) => svg.replace(/ data-typst-label="[^"]*"/g, "");
  return seen(one) !== seen(other);
}
