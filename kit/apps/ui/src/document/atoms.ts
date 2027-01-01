// What stands for one place in a line of text and is not a letter: a formula, a citation,
// a reference, an acronym, an index mark. The same in a document and on a slide.

import type { AcronymForm } from "../wire/AcronymForm";
import type { CitationForm } from "../wire/CitationForm";
import type { Text } from "../wire/Text";
import type { InlineKind } from "../wire/InlineKind";
import type { ReferenceForm } from "../wire/ReferenceForm";
import type { Words } from "../words/en";

/** Whether an atom has a panel with something to change (a note is typed in on the page). */
export function hasPanel(atom: InlineKind): boolean {
  return ["Math", "Citation", "Reference", "IndexMark", "Acronym"].includes(atom.type);
}

/** An atom as a text of its own, to put at the caret. */
export function textWith(kind: InlineKind): Text {
  return [{ kind, revision: null, comments: [] }];
}

/** What a new formula is until something is typed: a formula cannot be empty. */
export const NEW_FORMULA: InlineKind = { type: "Math", value: { source: "x" } };

/** The ways to print a citation, with their words. */
export const CITATION_FORMS: Record<CitationForm, keyof Words> = {
  Parenthetical: "citation.parenthetical",
  Narrative: "citation.narrative",
  YearOnly: "citation.yearOnly",
};

/** The ways to print a reference, in words: what shows until its examples are known. */
export const REFERENCE_FORMS: Record<ReferenceForm, keyof Words> = {
  Auto: "reference.asLayout",
  Full: "form.full",
  Short: "form.short",
  Number: "form.number",
  Parens: "form.parens",
  Title: "form.title",
  Page: "form.page",
  WithPage: "form.withPage",
};

/** What a field of labels gives: those typed, with a comma between two, the first apart. `null` when there is none. */
export function labelsOf(typed: string): { label: string; more: string[] } | null {
  const [label, ...more] = typed.split(/[,;\s]+/).map((one) => one.replace(/^@/, "")).filter(Boolean);
  return label === undefined ? null : { label, more };
}

/** The ways to print an acronym. */
export const ACRONYM_FORMS: Record<AcronymForm, keyof Words> = {
  Auto: "acronym.auto",
  Short: "acronym.short",
  Long: "acronym.long",
  Plural: "acronym.plural",
};
