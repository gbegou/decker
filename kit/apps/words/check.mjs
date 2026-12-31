// Checks the words of the interface against the rules of docs/dev/wording.md.
//
//   npm run words:check               fails on a text that breaks a rule (check.mjs runs it)
//   npm run words:check -- --count    how many texts break each rule, exceptions included
//   npm run words:check -- --read     lists the hints and messages, for a person to read
//   npm run words:check -- fr         lists what the French translation misses, and what changed since
//
// It also fails on a text written in the code of the interface instead of the table, and on
// the spelling and the terms of the texts of the Rust and Python code (outside.mjs), and on a
// translation whose holes ({name}) are not those of its English (translations.mjs).
//
// The rules are in ui/src/words/rules.ts, the exceptions in ui/src/words/exceptions.ts.

import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { load } from "./load.mjs";
import { hardCoded, misworded } from "./outside.mjs";
import { compared, current, files } from "./translations.mjs";

const apps = fileURLToPath(new URL("..", import.meta.url));

const [{ en, parts }, { rules, violations }, { exceptions }, { readPo }, { fits }] = await load("en.ts", "rules.ts", "exceptions.ts", "po.ts", "holes.ts");
const found = violations(en);

/** Whether a violation is allowed. */
const allowed = ({ name, rule }) => exceptions[name]?.rules.includes(rule);

/** The exceptions that no text needs any more: they would hide a later mistake. */
function idle() {
  const broken = new Set(found.map(({ name, rule }) => `${rule} ${name}`));
  const listed = Object.entries(exceptions).flatMap(([name, { rules }]) => rules.map((rule) => `${rule} ${name}`));
  return listed.filter((entry) => !broken.has(entry));
}

/** Prints how many texts break each rule. */
function count() {
  for (const rule of Object.keys(rules)) console.log(`${rule.padEnd(10)} ${found.filter((one) => one.rule === rule).length}`);
  console.log(`texts      ${Object.keys(en).length}`);
}

/** Prints the texts a program cannot judge, part by part. */
function read() {
  const kinds = ["help", "explain", "hint", "status", "error", "question", "empty"];
  for (const [part, table] of Object.entries(parts)) {
    console.log(`\n${part}`);
    for (const [name, { kind, text }] of Object.entries(table)) if (kinds.includes(kind)) console.log(`  ${kind.padEnd(9)} ${name}: ${text}`);
  }
}

const named = ({ name, english }) => (name === null ? `“${english}”` : `${name}: “${english}”`);

/** Every translation beside the English of now. */
function translations() {
  const { texts, gone } = current(parts);
  return { gone, languages: files().map(({ language, path }) => ({ language, count: texts.length, ...compared(readPo(readFileSync(path, "utf8")), texts, fits) })) };
}

/** Prints what a translation misses, and what changed since it was made. */
function toDo(language) {
  const one = translations().languages.find((some) => some.language === language);
  if (!one) return console.error(`There is no ${language}.po in ui/src/words/languages: npm run words:update -- ${language} makes one.`);
  const list = (title, some) => console.log(`\n${title}: ${some.length}${some.map((entry) => `\n  ${named(entry)}`).join("")}`);
  list("Not translated", one.missing);
  list("The English changed since", one.changed);
  list("No longer in decker", one.gone);
  console.log(`\nnpm run words:update -- ${language} writes these in the file.`);
}

/** Prints what is wrong; the exit code says whether something is. */
function check() {
  const wrong = found.filter((one) => !allowed(one));
  for (const { name, rule, text, why } of wrong) console.error(`${name}: “${text}”\n    ${rule}: ${why}`);
  for (const entry of idle()) console.error(`exceptions.ts: “${entry}” is not needed any more`);
  const coded = hardCoded(apps, (text) => text in en);
  for (const { path, line, text } of coded) console.error(`${path}:${line}: “${text}”\n    written in the code: name it in ui/src/words/ and use say()`);
  const outside = misworded(apps, rules.spelling);
  for (const { path, line, text, why } of outside) console.error(`${path}:${line}: “${text}”\n    ${why}`);
  const { gone, languages } = translations();
  for (const text of gone) console.error(`words/rust_fragments.txt: “${text}” is not in the Rust code any more`);
  let broken = gone.length;
  for (const one of languages) {
    for (const entry of one.broken) console.error(`${one.language}.po: ${named(entry)}\n    “${entry.text}” does not have the same holes`);
    broken += one.broken.length;
    const left = [`${one.missing.length} not translated`, `${one.changed.length} changed in English`, `${one.gone.length} no longer used`];
    console.log(`${one.language}: ${one.count - one.missing.length} of ${one.count} texts translated (${left.join(", ")})`);
  }
  if (wrong.length + idle().length + coded.length + outside.length === 0) return broken === 0 ? 0 : 1;
  console.error(`\nThe rules are in docs/dev/wording.md; a text that must break one is named in ui/src/words/exceptions.ts, with the reason.`);
  return 1;
}

// The exit code is set rather than `process.exit` called: that would cut a long list short in a pipe.
if (process.argv.includes("--count")) count();
else if (process.argv.includes("--read")) read();
else if (process.argv[2]) toDo(process.argv[2]);
else process.exitCode = check();
