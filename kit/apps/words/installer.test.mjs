// The languages of the Windows installer, made from the translations.

import assert from "node:assert/strict";
import { test } from "node:test";
import { installerTexts, languageFile } from "../../installer/languages.mjs";

const script = 'LangString RUNNING ${LANG_ENGLISH} "It runs.$\\nClose it."\nLangString FILE ${LANG_ENGLISH} "A file"\n';

test("the English texts are read from the script", () => {
  assert.deepEqual(installerTexts(script), { RUNNING: "It runs.\nClose it.", FILE: "A file" });
});

test("a text with no translation is in English, and a language NSIS does not have is left out", () => {
  const entries = [{ name: "installer.RUNNING", text: 'Il est « ouvert ».\nFermez "tout".' }, { name: "installer.FILE", text: "" }];
  const made = languageFile(script, { fr: entries, br: entries }, (language) => language === "French");
  assert.equal(
    made,
    'LoadLanguageFile "${NSISDIR}\\Contrib\\Language files\\French.nlf"\n' +
      'LangString RUNNING ${LANG_FRENCH} "Il est « ouvert ».$\\nFermez $\\"tout$\\"."\nLangString FILE ${LANG_FRENCH} "A file"\n',
  );
});
