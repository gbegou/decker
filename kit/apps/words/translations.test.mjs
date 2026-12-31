// The files of translations beside the English: what the check finds, and what the update writes.

import assert from "node:assert/strict";
import { test } from "node:test";
import { SIGNS, compared, updated } from "./translations.mjs";

const header = { comments: ["# Ours"], name: null, english: "", text: "Language: fr\n" };
const entry = (name, english, text, comments = []) => ({ comments, name, english, text });
const now = [
  entry("save", "Save", undefined, ["#. command", "#: editing"]),
  entry("open", "Open…", undefined, ["#. command", "#: editing"]),
  entry("print", "Print", undefined, ["#. command", "#: editing"]),
  entry(null, "The disk is full.", undefined, ["#: disk.rs"]),
];
const before = [
  header,
  entry("save", "Save", "Enregistrer", ["# Not « Sauvegarder »", "#: old.ts"]),
  entry("open", "Open", "Ouvrir"),
  entry("gone", "Gone", "Parti"),
  entry(null, "The disk is full.", "Le disque est plein."),
];
/** Stands for `fits` of holes.ts: a text here has no holes, except those said wrong. */
const fits = (text) => !text.includes("{");

test("what is missing, changed and gone is told", () => {
  const { missing, changed, gone, broken } = compared(before, now, fits);
  assert.deepEqual([missing, changed, gone].map((some) => some.map(({ name }) => name)), [["print"], ["open"], ["gone"]]);
  assert.equal(broken.length, 0);
  assert.equal(compared([header, entry("save", "Save", "{x}")], now, fits).broken.length, 1);
});

test("the update adds, marks and drops, and keeps the comments of a translator", () => {
  const after = updated(before, now, "xx");
  assert.deepEqual(after[1], entry("save", "Save", "Enregistrer", ["# Not « Sauvegarder »", "#. command", "#: editing"]));
  assert.deepEqual(after[2], entry("open", "Open…", "Ouvrir", ["#. command", "#: editing", "#, fuzzy", '#| msgid "Open"']));
  assert.deepEqual(after[3], entry("print", "Print", "", ["#. command", "#: editing"]));
  assert.equal(after.length, 5);
  // The mark stays until the translator takes it off.
  assert.deepEqual(updated(after, now, "xx"), after);
  assert.deepEqual(compared(after, now, fits).changed.map(({ name }) => name), ["open"]);
});

test("a sentence of the Rust side put otherwise keeps its translation, marked", () => {
  const old = [header, entry(null, "The folder {1} is full.", "Le dossier {1} est plein.", ["#: disk.rs"]), entry(null, "Nothing to print.", "Rien.", ["#: disk.rs"])];
  const texts = [
    entry(null, "The folder {1} is already full.", undefined, ["#: disk.rs"]),
    entry(null, "Nothing to print at all.", undefined, ["#: other.rs"]),
  ];
  const { missing, changed, gone } = compared(old, texts, fits);
  assert.deepEqual([missing, changed, gone].map((some) => some.length), [1, 1, 1]);
  const [, first, second] = updated(old, texts, "xx");
  assert.deepEqual(first, entry(null, "The folder {1} is already full.", "Le dossier {1} est plein.", ["#: disk.rs", "#, fuzzy", '#| msgid "The folder {1} is full."']));
  assert.equal(second.text, "");
});

test("French gets its unbreakable spaces and its apostrophes", () => {
  assert.equal(SIGNS.fr("Remplacer « {name} » ? L'autre : 5 % !"), "Remplacer «\u00a0{name}\u00a0»\u202f? L’autre\u00a0: 5\u00a0%\u202f!");
  assert.equal(SIGNS.fr("val :snake"), "val :snake");
});
