// What a window does with the extensions the host lists: the names in the person's language, and which macros and
// templates are there to be used. An extension that is off, or that cannot be used, adds nothing.

import type { Extension } from "../wire/Extension";
import type { InLanguage } from "../wire/InLanguage";
import type { MacroEntry } from "../wire/MacroEntry";
import type { TemplateEntry } from "../wire/TemplateEntry";

/** Something an extension names, in English and maybe in other languages. */
interface Named extends InLanguage {
  translated: { [language in string]?: InLanguage };
}

/** The language the interface is shown in. */
const shown = (): string => document.documentElement.lang || "en";

/** The name and the description of something in a language, each in English when it is not said there. */
export function inLanguage(one: Named, language = shown()): InLanguage {
  const said = one.translated[language] ?? one.translated[language.split("-")[0]!];
  return { name: said?.name || one.name, description: said?.description || one.description };
}

/** The extensions that add something. */
export const used = (extensions: readonly Extension[]): Extension[] => extensions.filter((one) => one.is_on && one.problem === null);

/** The documents to start from that they offer. */
export const templatesOf = (extensions: readonly Extension[]): TemplateEntry[] => used(extensions).flatMap((one) => one.templates);

/** The macro a shortcut runs: the first that has it. */
export const macroOf = (extensions: readonly Extension[], shortcut: string): MacroEntry | undefined =>
  used(extensions).flatMap((one) => one.macros).find((macro) => macro.key === shortcut);
