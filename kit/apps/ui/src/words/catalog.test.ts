import { expect, test } from "vitest";
import { Catalog } from "./catalog";
import { fits } from "./holes";
import { languages, localeFor, localeOfNew, systemLanguage } from "./language.svelte";
import { readPo, writePo } from "./po";
import french from "./languages/fr.po?raw";

const file = `
msgid ""
msgstr "Language: fr\\n"

#. label
msgctxt "zoomIn"
msgid "Zoom in"
msgstr "Zoom avant"

msgctxt "status.pages"
msgid "{count} {count|page|pages}"
msgstr "{count} {count|page|pages}"

msgctxt "find.count"
msgid "{at} of {of}"
msgstr "{at} sur {total}"

msgctxt "undo"
msgid "Undo"
msgstr ""

msgid "Could not save “{1}”: {2}. {3}"
msgstr "Impossible d’enregistrer « {1} » : {2}. {3}"

msgid "Could not save “{1}”: its folder was not found. Choose another folder."
msgstr "Impossible d’enregistrer « {1} » : son dossier est introuvable. Choisissez un autre dossier."

msgid "the disk is full"
msgstr "le disque est plein"

msgid "Free some space, then try again."
msgstr "Libérez de la place, puis réessayez."

msgid "Could not remove the label: {count} cross-references use it."
msgstr "Impossible de retirer l’étiquette : {count} {count|renvoi l’utilise|renvois l’utilisent}."
`;
const small = new Catalog("fr", file);

test("a text is found by its name", () => expect(small.text("zoomIn", "Zoom in")).toBe("Zoom avant"));

test("a text without a translation, or whose holes are not those of the English, stays in English", () => {
  expect(small.text("undo", "Undo")).toBeNull();
  expect(small.text("redo", "Redo")).toBeNull();
  expect(small.text("find.count", "{at} of {of}")).toBeNull();
});

test("a translation still shows when only the words of the English changed", () => {
  expect(small.text("zoomIn", "Enlarge")).toBe("Zoom avant");
});

test("a sentence of the Rust side is found from what it says, and what is in it too", () => {
  expect(small.sentence("Could not save “tank.dkw”: the disk is full. Free some space, then try again.")).toBe(
    "Impossible d’enregistrer « tank.dkw » : le disque est plein. Libérez de la place, puis réessayez.",
  );
});

test("the sentence that says most of it is the one taken", () => {
  expect(small.sentence("Could not save “a.dkw”: its folder was not found. Choose another folder.")).toBe(
    "Impossible d’enregistrer « a.dkw » : son dossier est introuvable. Choisissez un autre dossier.",
  );
});

test("words with no translation come back as they are", () => {
  expect(small.sentence("Sluice tide")).toBe("Sluice tide");
  expect(small.sentence("")).toBe("");
});

test("one or several is chosen in a sentence too", () => {
  expect(small.sentence("Could not remove the label: 3 cross-references use it.")).toBe("Impossible de retirer l’étiquette : 3 renvois l’utilisent.");
});

test("what a translation must show is what the English shows", () => {
  expect(fits("{b} et {a}", "{a} and {b}")).toBe(true);
  expect(fits("{a}", "{a} and {b}")).toBe(false);
  expect(fits("{a} et {c}", "{a} and {b}")).toBe(false);
  expect(fits("{a} et {b", "{a} and {b}")).toBe(false);
  // One or several may be chosen where English does not, by a number it has.
  expect(fits("{done} {done|prêt|prêts}", "{done} ready")).toBe(true);
});

test("a file is read and written without a change", () => {
  const text = french.replace(/\r\n/g, "\n");
  expect(writePo(readPo(text))).toBe(text);
});

test("the last entry of a file is read, whatever ends it", () => {
  expect(readPo('msgid "a"\nmsgstr "b"\n\n\n')).toEqual([{ comments: [], name: null, english: "a", text: "b" }]);
});

test("the French speaks French", () => {
  const catalog = new Catalog("fr", french);
  expect(catalog.text("save", "Save")).toBe("Enregistrer");
  expect(catalog.sentence("Could not save “tank.dkw”: the disk is full. Free some space, then try again.")).toContain("le disque est plein");
  expect(catalog.sentence("decker doesn't know the attribute `colour`, used 3 times.")).toBe("decker ne connaît pas l’attribut `colour`, utilisé 3 fois.");
});

test("the language of the system is the nearest one there is, else English", () => {
  expect(languages).toContain("fr");
  expect(systemLanguage(["fr-CA", "en"])).toBe("fr");
  expect(systemLanguage(["ja-JP"])).toBe("en");
  expect(systemLanguage(["ja-JP", "fr"])).toBe("fr");
  expect(systemLanguage(["en-GB", "fr"])).toBe("en");
});

test("a new document takes the language of the interface, as the system writes it", () => {
  expect(localeFor("fr", ["fr-FR", "en"])).toBe("fr-FR");
  expect(localeFor("fr", ["en-GB", "fr-CA"])).toBe("fr-CA");
  // The interface is not in the language of the system.
  expect(localeFor("fr", ["en-GB"])).toBe("fr");
  expect(localeFor("fr", ["en-CA"])).toBe("fr-CA");
  expect(localeFor("en", ["fr-FR"])).toBe("en-GB");
  expect(localeFor("en", ["fr-CA"])).toBe("en-CA");
  expect(localeFor("en", [])).toBe("en");
  // A language chosen for new documents with its region is taken as it is.
  expect(localeOfNew("en-US")).toBe("en-US");
});

test("a hole for a number, or for an app, holds nothing else", () => {
  const said = new Catalog("fr", 'msgid "{count} pages"\nmsgstr "{count} pages lues"\n\nmsgid "About {app}"\nmsgstr "À propos de {app}"\n');
  expect(said.sentence("12 pages")).toBe("12 pages lues");
  expect(said.sentence("some pages")).toBe("some pages");
  expect(said.sentence("About decker Write")).toBe("À propos de decker Write");
  expect(said.sentence("About tides")).toBe("About tides");
});
