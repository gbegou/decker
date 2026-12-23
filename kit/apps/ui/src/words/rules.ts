// The rules of docs/dev/wording.md that a program can check, for `npm run words:check`.
//
// Each rule looks at one text and says what is wrong with it, or nothing. What needs a
// reader (is this the word of the trade? is the hint needed?) is not here: the check lists
// the hints and messages for that instead (`npm run words:check -- --read`).

import type { Kind, Text } from "./kinds";

/** The short texts, read at a glance: no article, no pronoun, no full stop. */
const short: readonly Kind[] = ["heading", "label", "option", "command"];
/** The texts that are sentences to the person. */
const sentences: readonly Kind[] = ["help", "explain", "hint", "error", "question", "empty"];

/** The most words a short text may have, without its unit and its holes (rule 9). */
const lengths: Partial<Record<Kind, number>> = { heading: 2, label: 3, option: 4, command: 4 };

/** British spellings and the American ones; the word may go on ("colours", "organised"). */
const british: readonly (readonly [RegExp, string])[] = [
  [/colour/i, "color"],
  [/\bcentre/i, "center"],
  [/behaviour/i, "behavior"],
  [/licence/i, "license"],
  [/\bgrey/i, "gray"],
  [/favour/i, "favor"],
  [/neighbour/i, "neighbor"],
  [/honour/i, "honor"],
  [/catalogue/i, "catalog"],
  [/programme\b/i, "program"],
  [/misspelt|\bspelt\b/i, "misspelled"],
  [/\blearnt\b/i, "learned"],
  [/anticlockwise/i, "counterclockwise"],
  [/\bwhilst\b/i, "while"],
  [/\btowards\b/i, "toward"],
  [/cancelled|cancelling/i, "canceled"],
  [/labelled|labelling/i, "labeled"],
  [/modelled|modelling/i, "modeled"],
  [/\b(?:milli|centi|kilo)?metres?\b/i, "meter"],
  [/\b(?:organ|recogn|summar|custom|normal|optim|minim|maxim|initial|synchron|capital|italic|local|visual|util|anonym|emphas|categor|standard)is(?:e|ed|es|ing|ation)\b/i, "-ize"],
  [/\banalys(?:e|ed|es|ing)\b(?!\s+of)/i, "analyze"],
];

/** Names that keep their capitals inside a label; words in capitals (PDF, DOI) and with a digit do too. */
const names = new Set(
  (
    "LaTeX BibTeX Typst Word PowerPoint Markdown Python Beamer Git GitHub CeTZ Crossref DataCite arXiv " +
    "Talk Stage Write Library Kit Roman US Letter Oxford United Kingdom States Canada Australia Switzerland Portugal Brazil " +
    "English French German Spanish Italian Portuguese " +
    "Enter Escape Tab Shift Ctrl Alt Space Page Down Up Home End Backspace Delete I"
  ).split(" "),
);

/** A text without its holes, its brackets and its unit: the words the reader counts. */
function counted(text: string): string[] {
  return text
    .replace(/\{\w+\|([^|{}]*)\|[^|{}]*\}/g, "$1")
    .replace(/\{\w+\}/g, "")
    .replace(/\([^)]*\)/g, "")
    .split(/[\s/]+/)
    .filter((word) => /[\p{L}\p{N}]/u.test(word) && !/^(?:and|or)$/i.test(word));
}

/** The names of the rules, for `exceptions.ts`. */
export type Rule = "article" | "pronoun" | "stop" | "colon" | "length" | "button" | "spelling" | "entry" | "reference" | "capitals" | "dots" | "sentence";

/** What each rule says of a text: what is wrong, or `null`. */
export const rules: Record<Rule, (text: Text) => string | null> = {
  // Rules 1 and 3: "Text color", "Delete row".
  article: ({ kind, text }) =>
    short.includes(kind) && /(?:^|\s)(?:the|a|an)\s/i.test(text) ? "an article in a short text: modifier first, or verb and noun" : null,
  // Rule 4.
  pronoun: ({ kind, text }) =>
    short.includes(kind) && /\b(?:its?|itself|they|them|their|theirs|ones?|this|these|those)\b/i.test(text)
      ? "a pronoun: name the thing"
      : null,
  // Rules 3 and 8: a sentence of the status bar has no full stop either, unless there are several.
  stop: ({ kind, text }) =>
    (short.includes(kind) || kind === "name" || (kind === "status" && !/[.!?:] /.test(text))) && /[^.]\.$/.test(text) && !/ al\.$/.test(text)
      ? "a full stop after a short text"
      : null,
  // Rule 9.
  colon: ({ text }) => (/:$/.test(text) ? "a colon at the end: the layout separates" : null),
  length: ({ kind, text }) => {
    const most = lengths[kind];
    const has = counted(text).length;
    return most !== undefined && has > most ? `${has} words, at most ${most} in a ${kind}` : null;
  },
  // Rule 8: a button says what it does.
  button: ({ kind, text }) => (kind === "command" && /^(?:yes|no|ok|okay)\b/i.test(text) ? "a button is a verb for what it does" : null),
  spelling: ({ text }) => {
    const found = british.find(([wrong]) => wrong.test(text));
    return found ? `British spelling: ${found[1]}` : null;
  },
  // Rule 6.
  entry: ({ text }) => (/\bworks?\b/i.test(text) ? "an item of the bibliography is an entry; for the verb, say it otherwise" : null),
  reference: ({ kind, text }) =>
    short.includes(kind) && /(?<!cross-)\breferences?\b/i.test(text) ? "reference: is it an entry, a citation or a cross-reference?" : null,
  // Rule 3: sentence case.
  capitals: ({ kind, text }) => {
    if (!short.includes(kind)) return null;
    const words = text.replace(/\{[^}]*\}/g, "").match(/[\p{L}][\p{L}\p{N}-]*/gu) ?? [];
    const wrong = words.slice(1).find((word) => /^\p{Lu}[\p{Ll}-]+$/u.test(word) && !names.has(word));
    return wrong ? `“${wrong}” has a capital: sentence case` : null;
  },
  dots: ({ text }) => (/\.\.\./.test(text) ? "three dots instead of …" : null),
  // Rules 5 and 8: hints and messages are sentences; a hole at the end brings its own ("Could not open the file. {why}").
  sentence: ({ kind, text }) => (sentences.includes(kind) && !/[.?!…}]$/.test(text.replace(/\)$/, "")) ? `a ${kind} is a sentence, with a full stop` : null),
};

/** A text that breaks a rule. */
export interface Violation {
  name: string;
  rule: Rule;
  text: string;
  why: string;
}

/** Every violation of a table. */
export function violations(table: Record<string, Text>): Violation[] {
  return Object.entries(table).flatMap(([name, text]) =>
    (Object.keys(rules) as Rule[]).flatMap((rule) => {
      const why = rules[rule](text);
      return why ? [{ name, rule, text: text.text, why }] : [];
    }),
  );
}
