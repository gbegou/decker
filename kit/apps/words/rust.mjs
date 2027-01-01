// The sentences the Rust side says to a window, as a translator sees them: found in the code, with a name or a
// number for each hole.
//
// English stays in the Rust code, whole, where the sentence is made: a translation is found from the sentence
// itself (ui/src/words/catalog.ts, and the crate decker-words for the terminal). The tools for assistants go on in
// English.

import { readdirSync, readFileSync } from "node:fs";
import { join, relative } from "node:path";

/** The crates whose sentences no person reads. */
const CRATES = /^decker-(?:mcp|mode|corpus|mac)[\\/]/;
/** Code whose texts are not for the interface: reports for the developers, files that are written, formulas read aloud. */
const ASIDE = /[\\/](?:tests?|examples)[\\/]|[\\/]tests?[_.]|_tests\.rs|golden|write[\\/]debug|host[\\/]src[\\/]diagnosis[\\/](?!doctor)|latex[\\/]guide|cli[\\/]src[\\/](?:serve|mcp|host)\.rs|typeset[\\/]src[\\/]spoken|science[\\/]src[\\/](?:words|csl)|drawing_code|metafile[\\/]canvas|shell\.rs/;
/** What tells code, or a file that is written, from a sentence. */
const CODE = /<\/?\w+[:>]|xmlns|\{(?:HEAD|BOXES)\}|STYLEREF|^#|\\csname|emph\{|^\{\w*\}[^\p{L}]*\{\w*\}[^\p{L}]*$|^\W*$|\n.*\n|[\\$].*[_^{]\\?\w|^\{\w+\}[^\p{L}]*\w{0,3}$|^@|Application Support|DECKER_|\\\w+ \{/u;
/** A name of a font, or of a style of Word: every word of it has a capital. */
const NAME = /^(?:[\p{Lu}\d][\p{L}\d.]*(?: |$)){2,}$/u;

const lines = readFileSync(new URL("rust_fragments.txt", import.meta.url), "utf8").split("\n");

/** What looks like a sentence for a person, and is not one: lines of `rust_fragments.txt` that start with `- `. */
const ASIDES = new Set(lines.filter((line) => line.startsWith("- ")).map((line) => line.slice(2)));

/**
 * Words that are said inside a sentence, or alone, and that nothing tells from other code: the names of steps, and the
 * reasons. Each must be in the Rust code as it is here.
 */
export const FRAGMENTS = lines.filter((line) => line !== "" && !/^(?:#|[-+] )/.test(line));

/** What is said and made from pieces, which no literal of the code has whole: lines that start with `+ `. */
const MADE = lines.filter((line) => line.startsWith("+ ")).map((line) => line.slice(2));

/** A literal as the program says it, its holes named: `{}` by its rank, `{name:?}` by its name. */
function shown(literal) {
  let rank = 0;
  return literal
    .replace(/\\\n\s*/g, "")
    .replace(/\\([\\"nt])/g, (_, sign) => ({ n: "\n", t: "\t" })[sign] ?? sign)
    .replace(/\{\{|\}\}|\{(\w*)(?::[^{}]*)?\}/g, (found, name) => (found === "{{" ? "{" : found === "}}" ? "}" : `{${name || ++rank}}`));
}

/** Why a formula cannot be written in another format: said after "Could not convert a formula to LaTeX:", with a small letter. */
const REASON = /(?:MathError::Formula|OmmlError::Unconvertible|refusal)\(\s*(?:format!\(\s*)?$|#\[error\(\s*$/;
const FORMULAS = /convert[\\/]src[\\/]math[\\/]/;

/** Whether a literal reads as a sentence, or as the name of a step of two words. */
const isSentence = (text) => /^[\p{Lu}{“]/u.test(text) && /\p{Ll}{2,} [\p{L}{“]/u.test(text) && !CODE.test(text) && !NAME.test(text) && !ASIDES.has(text);

/** Every literal of the code, with where it is. */
function literals(crates) {
  return readdirSync(crates, { withFileTypes: true, recursive: true })
    .filter((entry) => entry.isFile() && entry.name.endsWith(".rs"))
    .map((entry) => join(entry.parentPath, entry.name))
    .filter((path) => !CRATES.test(relative(crates, path)) && !ASIDE.test(path) && !/[\\/]target[\\/]/.test(path))
    .sort()
    .flatMap((path) => {
      // Without the tests at the end of a file. Those of another file, `mod tests;`, may be named at its start.
      const code = readFileSync(path, "utf8").split(/#\[cfg\(test\)\]\s*(?:#\[[^\n]*\]\s*)*mod \w+ \{/)[0];
      const found = [...code.matchAll(/\/\/[^\n]*|r#"[\s\S]*?"#|'(?:[^'\\]|\\.)'|"((?:[^"\\]|\\[\s\S])*)"/g)];
      // A line of the log, and what a test expects, are not said to a person.
      const said = found.filter(({ 1: text, index }) => text && !/(?:expect|panic!|unreachable!|assert\w*!|(?:log::)?(?:info|debug|warn|error|trace)!)\(\s*$/.test(code.slice(Math.max(0, index - 80), index)));
      const isReason = (at) => FORMULAS.test(path) && REASON.test(code.slice(Math.max(0, at - 80), at));
      return said.map(({ 1: text, index }) => ({
        text: shown(text),
        where: relative(crates, path).replaceAll("\\", "/"),
        isReason: isReason(index) && /\p{L}{2}/u.test(text.replace(/\{[^}]*\}/g, "")),
      }));
    });
}

/** The sentences, each once with the first file it is in; and the fragments no code has any more. */
export function sentences(crates) {
  const found = new Map();
  const wanted = new Set(FRAGMENTS);
  for (const { text, where, isReason } of literals(crates)) if (!found.has(text) && (isReason || isSentence(text) || wanted.has(text))) found.set(text, where);
  for (const text of MADE) if (!found.has(text)) found.set(text, "words/rust_fragments.txt");
  return { found, gone: FRAGMENTS.filter((text) => !found.has(text)) };
}
