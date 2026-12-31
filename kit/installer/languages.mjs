// The languages of the Windows installer: the file NSIS reads, made from the translations of the interface
// (apps/ui/src/words/languages/*.po). The English texts are in windows.nsi, and the check and the update of the
// translations read them there (apps/words/translations.mjs).

/** The texts of windows.nsi, by their names. */
export function installerTexts(script) {
  const texts = [...script.matchAll(/^LangString (\w+) \$\{LANG_ENGLISH\} "(.*)"$/gm)];
  return Object.fromEntries(texts.map(([, name, text]) => [name, text.replaceAll("$\\n", "\n").replaceAll('$\\"', '"')]));
}

/** The name a translation has in the files. */
export const nameOf = (text) => `installer.${text}`;

/** A text as NSIS writes it. */
const written = (text) => `"${text.replaceAll("$", "$$$$").replaceAll('"', '$\\"').replaceAll("\n", "$\\n")}"`;

/**
 * What windows.nsi includes for some languages. `translations` has, by the tag of each, the entries of its file; `has`
 * says whether NSIS has a language, by its name in English ("French"). One it does not have is left out: the
 * installer is then in English. So is a text with no translation.
 */
export function languageFile(script, translations, has) {
  const texts = Object.entries(installerTexts(script));
  const names = new Intl.DisplayNames(["en"], { type: "language" });
  return Object.entries(translations)
    .map(([tag, entries]) => ({ language: names.of(tag), said: new Map(entries.map(({ name, text }) => [name, text])) }))
    .filter(({ language }) => has(language))
    .map(({ language, said }) => {
      const lines = texts.map(([name, english]) => `LangString ${name} \${LANG_${language.toUpperCase()}} ${written(said.get(nameOf(name)) || english)}`);
      return [`LoadLanguageFile "\${NSISDIR}\\Contrib\\Language files\\${language}.nlf"`, ...lines, ""].join("\n");
    })
    .join("\n");
}
