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

/** The name with a number, by what a label is of: its first letters say it (`eq:energy`), as in `label_kinds.rs`. */
const REFERENCE_FULL: Record<string, keyof Words> = {
  sec: "reference.section",
  tab: "reference.table",
  tbl: "reference.table",
  eq: "reference.equation",
  lst: "reference.listing",
  thm: "reference.theorem",
};

/**
 * The ways to print the cross-reference to a label, each shown by an example of what it is of. The number in
 * parentheses is for equations; it is offered elsewhere only when the reference has it already.
 */
export function referenceForms(label: string, now: ReferenceForm): Partial<Record<ReferenceForm, keyof Words>> {
  const kind = label.split(":")[0]!;
  return {
    Full: REFERENCE_FULL[kind] ?? "reference.full",
    Number: "reference.number",
    ...(kind === "eq" || now === "Parens" ? { Parens: "reference.parens" as const } : {}),
    Page: "reference.page",
  };
}

/** The ways to print an acronym. */
export const ACRONYM_FORMS: Record<AcronymForm, keyof Words> = {
  Auto: "acronym.auto",
  Short: "acronym.short",
  Long: "acronym.long",
  Plural: "acronym.plural",
};
