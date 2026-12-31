// Keeps the files of translations (ui/src/words/languages/*.po) beside the English they were made from.
//
//   npm run words:update -- fr     brings fr.po up to date: adds what is new with no translation, marks what
//                                  changed in English, drops what is gone. Writes a new file for a new language.
//   npm run words:check -- fr      lists what fr.po misses, and what changed (check.mjs)
//
// How to translate is in docs/dev/translating.md.

import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { fileURLToPath } from "node:url";
import { installerTexts, nameOf } from "../../installer/languages.mjs";
import { load } from "./load.mjs";
import { sentences } from "./rust.mjs";

const apps = fileURLToPath(new URL("..", import.meta.url));
const folder = join(apps, "ui/src/words/languages");

const HEADER = (language) =>
  `Project-Id-Version: decker\nLanguage: ${language}\nMIME-Version: 1.0\nContent-Type: text/plain; charset=UTF-8\nContent-Transfer-Encoding: 8bit\n`;

const FUZZY = "#, fuzzy";
const isFuzzy = ({ comments }) => comments.some((line) => /^#,.*\bfuzzy\b/.test(line));
/** The comments this program writes; the others are a translator's, and stay. */
const isOurs = (line) => /^#(?:[.:|]|, fuzzy)/.test(line);

/** What tells an entry from the others: its name, or the sentence when it has none. */
const keyOf = ({ name, english }) => name ?? `\0${english}`;

const placeOf = ({ comments }) => comments.find((line) => line.startsWith("#: "));
const wordsOf = (text) => new Set(text.toLowerCase().match(/[\p{L}\p{N}_]+/gu) ?? []);

/** How much two sentences share, from 0 to 1: twice the words in both, over the words of each. */
function likeness(one, other) {
  const [a, b] = [wordsOf(one), wordsOf(other)];
  return (2 * [...a].filter((word) => b.has(word)).length) / (a.size + b.size || 1);
}

/** From this likeness on, a new sentence is taken for an old one put otherwise. */
const ALIKE = 0.6;

/**
 * The sentences without a name whose English was put otherwise: each new one with the entry it had before. That
 * entry is no longer in the program, is from the same file, and is the nearest.
 */
function reworded(own, texts) {
  const [now, had] = [texts, own].map((all) => new Set(all.map(keyOf)));
  const left = new Set(own.filter((one) => one.name === null && one.text !== "" && !now.has(keyOf(one))));
  const pairs = new Map();
  for (const text of texts.filter((one) => one.name === null && !had.has(keyOf(one)))) {
    const [nearest] = [...left]
      .filter((old) => placeOf(old) === placeOf(text))
      .map((old) => ({ old, like: likeness(old.english, text.english) }))
      .filter(({ like }) => like >= ALIKE)
      .sort((a, b) => b.like - a.like);
    if (!nearest) continue;
    left.delete(nearest.old);
    pairs.set(keyOf(text), nearest.old);
  }
  return pairs;
}

/** The signs a language wants, put right by the update so that nobody has to find them on a keyboard. */
export const SIGNS = {
  // Unbreakable spaces: before : and % and inside the quotation marks, thin before ; ? and !
  fr: (text) =>
    text
      .replaceAll("'", "’")
      .replace(/ (?=[:%](?!\w)|»)|(?<=«) /g, "\u00a0")
      .replace(/ (?=[;?!])/g, "\u202f"),
};

/** The English of now: the texts of the table, those of the Windows installer, then the sentences of the Rust side, each with where it is from. */
export function current(parts, crates = join(apps, "../crates")) {
  const table = Object.entries(parts).flatMap(([part, texts]) =>
    Object.entries(texts).map(([name, { kind, text }]) => ({ comments: [`#. ${kind}`, `#: ${part}`], name, english: text })),
  );
  const script = readFileSync(join(apps, "../installer/windows.nsi"), "utf8");
  const installer = Object.entries(installerTexts(script)).map(([name, english]) => ({ comments: ["#: installer/windows.nsi"], name: nameOf(name), english }));
  const { found, gone } = sentences(crates);
  const said = [...found].map(([english, where]) => ({ comments: [`#: ${where}`], name: null, english }));
  return { texts: [...table, ...installer, ...said], gone };
}

/** What is wrong with the translations of a file, or not done yet. */
export function compared(entries, texts, fits) {
  const [, ...own] = entries;
  const now = new Map(texts.map((one) => [keyOf(one), one]));
  const done = new Map(own.map((one) => [keyOf(one), one]));
  const translated = own.filter(({ text }) => text !== "");
  const otherwise = reworded(own, texts);
  const kept = new Set(otherwise.values());
  return {
    /** Holes that differ from the English beside them: the window would show the English. */
    broken: translated.filter(({ text, english }) => !fits(text, english)),
    /** Nothing in this language: shown in English. */
    missing: texts.filter((one) => !done.get(keyOf(one))?.text && !otherwise.has(keyOf(one))),
    /** The English has changed since. The translation still shows if its holes fit; one of a sentence without a name, after an update. */
    changed: translated.filter((one) => kept.has(one) || isFuzzy(one) || (now.get(keyOf(one)) ?? one).english !== one.english),
    /** No longer in the program. */
    gone: own.filter((one) => !now.has(keyOf(one)) && !kept.has(one)),
  };
}

/** The entries brought to the English of now. */
export function updated(entries, texts, language) {
  const [header, ...own] = entries;
  const done = new Map(own.map((one) => [keyOf(one), one]));
  const signs = SIGNS[language] ?? ((text) => text);
  const otherwise = reworded(own, texts);
  const brought = texts.map(({ comments, name, english }) => {
    const key = keyOf({ name, english });
    const old = done.get(key) ?? otherwise.get(key);
    const theirs = old?.comments.filter((line) => !isOurs(line)) ?? [];
    const has = old && old.text !== "";
    // Kept until the translator takes the mark off: what the English was, and that it changed.
    const was = has && old.english !== english ? [FUZZY, `#| msgid ${JSON.stringify(old.english)}`] : has ? old.comments.filter((line) => /^#(?:\||, fuzzy)/.test(line)) : [];
    return { comments: [...theirs, ...comments, ...was], name, english, text: has ? signs(old.text) : "" };
  });
  return [header, ...brought];
}

/** The files of translations, with their language. */
export const files = () =>
  readdirSync(folder)
    .filter((file) => file.endsWith(".po"))
    .map((file) => ({ language: basename(file, ".po"), path: join(folder, file) }));

async function update(language) {
  if (!/^[a-z]{2,3}(?:-[A-Za-z]+)*$/.test(language ?? "")) {
    console.error("Say which language: npm run words:update -- fr");
    return 1;
  }
  const [{ parts }, { readPo, writePo }] = await load("en.ts", "po.ts");
  const path = join(folder, `${language}.po`);
  const before = existsSync(path) ? readPo(readFileSync(path, "utf8")) : [{ comments: [], name: null, english: "", text: HEADER(language) }];
  const { texts } = current(parts);
  const after = updated(before, texts, language);
  writeFileSync(path, writePo(after));
  const count = after.slice(1).filter(({ text }) => text !== "").length;
  console.log(`${path}: ${count} of ${texts.length} texts translated, ${after.filter(isFuzzy).length} to look at again.`);
  return 0;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) process.exitCode = await update(process.argv[2]);
