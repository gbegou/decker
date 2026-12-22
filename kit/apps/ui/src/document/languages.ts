// The languages the window offers: for the language of the document, of a passage, and
// the name shown for a tag.
//
// A tag is a BCP 47 language tag with its region: `en-GB`, `fr`, `pt-BR`. The special tag
// `zxx` means "no language": the text is not checked and not hyphenated.

import type { LanguageUse } from "../wire/LanguageUse";
import type { Words } from "../words/en";
import { say } from "../words/words";

/** The tag that means "no proofing". */
export const NO_PROOFING = "zxx";

/** The languages decker has something for, with their regions, and where their name is. */
export const COMMON: readonly { tag: string; words: keyof Words }[] = [
  { tag: "en-US", words: "language.en-US" },
  { tag: "en-GB", words: "language.en-GB" },
  // British with the Oxford "-ize" spellings (a registered variant of BCP 47).
  { tag: "en-GB-oxendict", words: "language.en-GB-oxendict" },
  { tag: "en-CA", words: "language.en-CA" },
  { tag: "en-AU", words: "language.en-AU" },
  { tag: "fr", words: "language.fr" },
  { tag: "fr-CA", words: "language.fr-CA" },
  { tag: "fr-CH", words: "language.fr-CH" },
  { tag: "de", words: "language.de" },
  { tag: "es", words: "language.es" },
  { tag: "it", words: "language.it" },
  { tag: "pt-PT", words: "language.pt-PT" },
  { tag: "pt-BR", words: "language.pt-BR" },
];

/** The names of tags without a region, which stand for the language as a whole. */
const BARE: Record<string, keyof Words> = {
  en: "language.en",
  fr: "language.fr",
  de: "language.de",
  es: "language.es",
  it: "language.it",
  pt: "language.pt",
};

/** The name of a language for a person: "English (United Kingdom)"; the tag itself when decker has no name. */
export function languageName(tag: string): string {
  if (tag === NO_PROOFING) return say("language.none");
  const known = COMMON.find((entry) => entry.tag === tag)?.words ?? BARE[tag];
  return known ? say(known) : tag;
}

/** The part of a tag before the region: `en` for `en-GB`. */
export const languageOf = (tag: string): string => tag.split("-")[0] ?? tag;

/** One line of a list of languages to choose from. */
export interface Choice {
  /** The tag chosen; `null` is "as the document" (the language of a passage is cleared). */
  tag: string | null;
  /** What the person reads. */
  label: string;
  /** Said in small beside the label: "no dictionary"; empty for none. */
  note: string;
  /** Whether the line starts the part of the list that is not the document's own languages. */
  common: boolean;
}

/**
 * The list of a language menu: "Same as document", "No proofing", the languages the document
 * uses (with a note when decker has no dictionary for one), then the common ones that are
 * not there yet. Each tag shows once.
 */
export function choices(used: LanguageUse[]): Choice[] {
  const list: Choice[] = [
    { tag: null, label: say("language.same"), note: "", common: false },
    { tag: NO_PROOFING, label: say("language.none"), note: "", common: false },
  ];
  const seen = new Set<string>([NO_PROOFING]);
  for (const language of used) {
    if (seen.has(language.tag)) continue;
    seen.add(language.tag);
    const note = language.has_dictionary ? "" : say("language.noDictionary");
    list.push({ tag: language.tag, label: languageName(language.tag), note, common: false });
  }
  let first = true;
  for (const { tag, words } of COMMON) {
    if (seen.has(tag)) continue;
    list.push({ tag, label: say(words), note: "", common: first });
    first = false;
  }
  return list;
}

/** Whether a tag looks like one: letters, then groups of letters or digits after hyphens. */
export function isTag(text: string): boolean {
  return /^[A-Za-z]{2,3}(-[A-Za-z0-9]{2,8})*$/.test(text.trim());
}
