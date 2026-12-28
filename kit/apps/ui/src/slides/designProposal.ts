// What the review panel says of a proposal about a layout, a theme or the title block: the fields that
// would change, in the words of the panels that set them, and the slides that can show it.

import { shown, type Shown, type ShownChange } from "../document/proposedFields";
import type { Presentation } from "../wire/Presentation";
import type { ProposedField } from "../wire/ProposedField";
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
  line_spacing: "inspect.lineSpacing",
  hide_theme_elements: "design.hideTheme",
  palette: "inspect.palette",
  placeholders: "placeholder.heading",
  prefix: "placeholder.prefix",
  quiet: "inspect.quiet",
  rect: "inspect.place",
  size: "inspect.textSize",
  space_after: "inspect.spaceAfter",
  space_before: "inspect.spaceBefore",
  vertical: "inspect.vertical",
};

/** The names of the fields of the title block and the settings of a presentation, in the same way. */
const HEAD: Record<string, Name> = {
  abstract: "whole.summary",
  affiliations: "whole.institutions",
  authors: "whole.authors",
  citation_style: "layout.citations",
  date: "whole.date",
  email: "whole.authorEmail",
  height: "review.slideHeight",
  hide_authors: "pdf.hideAuthors",
  keywords: "whole.keywords",
  language: "whole.language",
  pdf_standard: "pdf.standard",
  preamble: "review.preamble",
  slide_numbers: "whole.slideNumbers",
  title: "whole.documentTitle",
  width: "review.slideWidth",
};

/** The lists whose things have a name, which comes before that of the field: "title: Text size". */
const NAMED = ["placeholders", "authors"];

/** The name of a field, from those of one of the two tables. */
function nameOf(path: string[], names: Record<string, Name>): string {
  const last = path.at(-1) ?? "";
  // `file.subject` is said whole: it is of the PDF.
  if (path[0] === "file") return path.join(".");
  const words = Object.hasOwn(names, last) ? say(names[last]!) : last;
  return NAMED.includes(path[0]!) && path.length > 1 ? `${path[1]}: ${words}` : words;
}

/** A value as the panel shows it: a color of the theme by its name. */
function valueOf(value: unknown): Shown {
  const role = ROLES.find((one) => one === value);
  return role ? { words: say(`color.${role}`) } : shown(value);
}

/** The fields of a layout or a theme that would change, in words. */
export function changesInWords(changes: ProposedField[]): ShownChange[] {
  return changes.map(({ path, before, to }) => ({ name: nameOf(path, FIELDS), before: valueOf(before), to: valueOf(to) }));
}

/** The fields of the title block and the settings that would change, in words. */
export function headInWords(changes: ProposedField[]): ShownChange[] {
  return changes.map(({ path, before, to }) => ({ name: nameOf(path, HEAD), before: shown(before), to: shown(to) }));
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
