// The texts that may break a rule of docs/dev/wording.md, each with the reason.
//
// The check (`npm run words:check`) fails on a text that breaks a rule and is not here, and on
// an exception that is no longer needed. Before adding one, try to write the text otherwise.

import type { Name } from "./en";
import type { Rule } from "./rules";

/** Why a text may break the rules named. */
export interface Exception {
  rules: readonly Rule[];
  reason: string;
}

/** The exceptions, by the name of the text. */
export const exceptions: Partial<Record<Name, Exception>> = {
  "layout.figuresBySection": {
    rules: ["length"],
    reason: "Figures and tables are numbered by section together: naming one of them only would be wrong.",
  },
  "pdf.Slides": { rules: ["pronoun"], reason: "One is a number here: how many pages a slide has." },
  "pdf.Clicks": { rules: ["pronoun"], reason: "One is a number here: how many pages a click has." },
  "tags.withTheRest": { rules: ["article", "length"], reason: "The rest is what has no tag: no shorter text says it." },
  "inspect.numbers1": { rules: ["stop"], reason: "The stop is part of the number, as the list shows it." },
  "inspect.numbersA": { rules: ["stop"], reason: "The stop is part of the number, as the list shows it." },
  "inspect.numbersI": { rules: ["stop"], reason: "The stop is part of the number, as the list shows it." },
  "inspect.numbersUpper": { rules: ["stop"], reason: "The stop is part of the number, as the list shows it." },
  "inspect.numbersRoman": { rules: ["stop"], reason: "The stop is part of the number, as the list shows it." },
  "review.takeTheirs": { rules: ["pronoun"], reason: "The card names the co-author and shows both: the choice is mine or theirs." },
  "manager.apart": { rules: ["length"], reason: "Two things are called a key: its whole name is Citation key." },
  "manager.newKeys": { rules: ["length"], reason: "Two things are called a key: its whole name is Citation key." },
  "manager.compare.change": {
    rules: ["length"],
    reason: "The title of a proposal says that nothing is changed yet, and which entry it is about.",
  },
};
