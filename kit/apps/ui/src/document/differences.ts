// The names and values of the two sides of a choice between ours and theirs, in the words of the panels.
//
// The Rust side gives each side line by line with the names the files have (`numbers_on_demand`);
// a person knows them by what the panels call them ("Number on demand").

import { fieldLabel } from "../parts/bibliography/bibEntries";
import type { Difference } from "../wire/Difference";
import type { ReadableLine } from "../wire/ReadableLine";
import type { Name } from "../words/en";
import { say } from "../words/words";
import { languageName } from "./languages";

/** How the names of the sections of the notation lists start. */
const GROUP = "groups.";

/** The fields of the title block, by the names of the panels that have them. */
const TITLE: Record<string, Name> = {
  title: "whole.documentTitle",
  abstract: "whole.summary",
  authors: "whole.authors",
  author: "whole.authors",
  institutions: "whole.institutions",
  affiliations: "whole.institutions",
  keywords: "whole.keywords",
  date: "whole.date",
  language: "whole.language",
  numbers_on_demand: "numbersOnDemand",
  hide_authors: "pdf.hideAuthors",
  editions: "edition.title",
  tags: "edition.shows",
  file: "pdf.metadata",
  anonymous: "pdf.anonymous",
  subject: "pdf.subject",
};

/** What is known of a picture. */
const PICTURE: Record<string, Name> = {
  caption: "picture.caption",
  author: "picture.credit",
  license: "picture.license",
  link: "picture.link",
};

/** The fields of a notation or an acronym. */
const NOTATION: Record<string, Name> = {
  description: "notations.description",
  units: "notations.units",
  short: "notations.short",
  long: "notations.long",
  style: "notations.style",
  group: "notations.group",
};

/** What a field is called where it is edited; its own name when no panel has it. */
export function fieldName(of: Difference["of"], name: string): string {
  if (of === "entry") return fieldLabel(name);
  const words = of === "title" ? TITLE : of === "picture" ? PICTURE : of === "notation" ? NOTATION : {};
  const word = Object.hasOwn(words, name) ? words[name] : undefined;
  return word ? say(word) : name.replaceAll("_", " ");
}

/** Whether a difference is about a section of the notation lists, which has no second name. */
export function isGroup(one: Pick<Difference, "of" | "name">): boolean {
  return one.of === "notation" && one.name.startsWith(GROUP);
}

/** What a choice is about: "Bibliography entry doe", "Title block: Date". */
export function titleOf(one: Pick<Difference, "of" | "name">): string {
  if (isGroup(one)) return say("review.differs.group", { name: one.name.slice(GROUP.length) });
  return say(`review.differs.${one.of}`, { name: one.of === "title" ? fieldName(one.of, one.name) : one.name });
}

/** The name before a value; empty when the card has it as its title. */
export function lineName(one: Pick<Difference, "of" | "name">, line: ReadableLine): string {
  return one.of === "title" && line.name === one.name ? "" : fieldName(one.of, line.name);
}

/** A value as it is read: a language by its name, a choice as yes or no. */
export function lineValue(one: Pick<Difference, "of">, line: ReadableLine): string {
  if (one.of === "title" && line.name === "language") return languageName(line.value);
  if (line.value === "true") return say("review.yes");
  if (line.value === "false") return say("review.no");
  return line.value;
}
