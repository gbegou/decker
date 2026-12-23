// The texts a person may read that are not in the words table: finds those written in the
// interface's own code, where they must not be, and checks the spelling and the terms of
// those of the Rust and Python code, where there is no table.
//
// It is a net, not a proof: a text put together from single words is not seen.

import { readdirSync, readFileSync } from "node:fs";
import { join, relative } from "node:path";
import { parse } from "svelte/compiler";
import ts from "typescript";

/** Attributes a person sees or hears. */
const SPOKEN = new Set(["title", "data-tip", "aria-label", "aria-description", "placeholder", "alt", "label"]);

/** Texts of the interface that are not words to translate, each with the reason. */
const ALLOWED = [
  /^decker(?: (?:Write|Stage|Talk|Library|Bibliography|Notations))?$/, // names
  /^10\.\d+\//, // a DOI, as an example
];

/** Code of the interface whose texts are written for the developers or are keys. */
const ASIDE = /ui[\\/]src[\\/](?:diagnosis[\\/]|talk[\\/]keys\.ts)/;

/** Texts of the Rust code that are recognized in the files of others, not said to a person. */
const RECOGNIZED = new Set(["works cited"]);

/** The files under a folder with one of the endings, those of the tests left out. */
function files(folder, ...endings) {
  return readdirSync(folder, { withFileTypes: true, recursive: true })
    .filter((entry) => entry.isFile() && endings.some((ending) => entry.name.endsWith(ending)))
    .map((entry) => join(entry.parentPath, entry.name))
    .filter((path) => !/node_modules|[\\/]target[\\/]|[\\/]tests?[\\/._]|[\\/]tests?_|_tests\.rs|\.test\.|[\\/]wire[\\/]|_wire|[\\/]words[\\/]/.test(path));
}

/** Whether a text reads like words for a person: two words, the first with a capital. */
const wordy = (text) => /^\p{Lu}[\p{Ll}'’]*[,:]? [\p{L}\d({“"]/u.test(text.trim()) && !ALLOWED.some((one) => one.test(text.trim()));

/** Whether the text is for the developer: an error thrown, a line of the console, a type. */
function hidden(node) {
  for (let up = node.parent; up; up = up.parent) {
    if (ts.isImportDeclaration(up) || ts.isTypeNode(up)) return true;
    if ((ts.isNewExpression(up) || ts.isCallExpression(up)) && /^(?:Error|TypeError|console\.\w+|invariant)$/.test(up.expression.getText())) return true;
    if (ts.isStatement(up)) return false;
  }
  return false;
}

/** The wordy literals of a TypeScript source, with their lines. */
function literals(source, shift = 0) {
  const tree = ts.createSourceFile("x.ts", source, ts.ScriptTarget.Latest, true);
  const found = [];
  const visit = (node) => {
    const text = ts.isStringLiteralLike(node) ? node.text : ts.isTemplateExpression(node) ? node.getText().slice(1, -1) : null;
    if (text !== null && wordy(text) && !hidden(node)) found.push({ line: tree.getLineAndCharacterOfPosition(node.getStart()).line + 1 + shift, text });
    ts.forEachChild(node, visit);
  };
  visit(tree);
  return found;
}

/** The texts in the markup of a component: between its tags, and in what is seen of an attribute.
 * `named` tells the name of a text of the table, which a component may be given. */
function markup(source, named) {
  const found = [];
  const line = (at) => source.slice(0, at).split("\n").length;
  const visit = (node, spoken) => {
    if (!node || typeof node !== "object") return;
    if (Array.isArray(node)) return node.forEach((one) => visit(one, spoken));
    if (node.type === "Text" && spoken && /\p{L}{2}/u.test(node.data) && !named(node.data) && !ALLOWED.some((one) => one.test(node.data.trim()))) {
      found.push({ line: line(node.start), text: node.data.trim() });
    }
    if (node.type === "Literal" && typeof node.value === "string" && wordy(node.value)) found.push({ line: line(node.start), text: node.value });
    for (const [key, value] of Object.entries(node)) if (key !== "parent") visit(value, node.type === "Attribute" ? SPOKEN.has(node.name) : spoken && !/Directive$/.test(node.type ?? ""));
  };
  visit(parse(source, { modern: true }).fragment, true);
  return found;
}

/** The texts written in the code of the interface, which belong in the words table. */
export function hardCoded(apps, named) {
  return ["ui", "write", "stage", "talk", "library"]
    .flatMap((name) => files(join(apps, name, "src"), ".ts", ".svelte"))
    .filter((path) => !ASIDE.test(path))
    .flatMap((path) => {
      const source = readFileSync(path, "utf8");
      if (path.endsWith(".ts")) return literals(source).map((one) => ({ ...one, path: relative(apps, path) }));
      const script = /(<script[^>]*>)([\s\S]*?)<\/script>/.exec(source);
      const shift = script ? source.slice(0, script.index + script[1].length).split("\n").length - 1 : 0;
      return [...markup(source, named), ...literals(script?.[2] ?? "", shift)].map((one) => ({ ...one, path: relative(apps, path) }));
    });
}

/** The literals of a Rust or Python source that have a space in them, without the tests at its end. */
function plain(source, python) {
  const code = source.split(/#\[cfg\(test\)\]\s*(?:#\[[^\n]*\]\s*)*mod /)[0];
  const pattern = python ? /"""[\s\S]*?"""|#[^\n]*|"((?:[^"\\\n]|\\.)*)"/g : /\/\/[^\n]*|r#"[\s\S]*?"#|'(?:[^'\\]|\\.)'|"((?:[^"\\]|\\[\s\S])*)"/g;
  return [...code.matchAll(pattern)]
    .filter((found) => found[1]?.includes(" ") && !/^\s*</.test(found[1]) && !RECOGNIZED.has(found[1]))
    .map((found) => ({ line: code.slice(0, found.index).split("\n").length, text: found[1].replace(/\\\n\s*/g, "") }));
}

/** Words that name something otherwise than the interface does (docs/dev/glossary.md). */
const TERMS = [
  [/\b(?:an?|the|no|this|these|\{\}|of|cited) works?\b|\bworks? (?:cited|\{\})/i, "an item of the bibliography is an entry"],
  [/\bremarks?\b/i, "what a check finds is a problem"],
  [/\bstill picture\b/i, "the picture of a video is its poster frame"],
  [/\bcapitals count\b/i, "match case"],
  ];

/** The texts of the Rust and Python code that break the spelling or the terms. */
export function misworded(apps, spelling) {
  const kit = join(apps, "..");
  const rust = [join(kit, "crates"), ...["write", "stage", "talk", "library"].map((name) => join(apps, name, "src-tauri", "src"))];
  const sources = [...rust.flatMap((folder) => files(folder, ".rs")), ...files(join(kit, "python", "decker"), ".py")];
  return sources.flatMap((path) =>
    plain(readFileSync(path, "utf8"), path.endsWith(".py")).flatMap(({ line, text }) => {
      const words = text.replace(/\{\w+[^}]*\}/g, "{}");
      const why = spelling({ kind: "error", text: words }) ?? TERMS.find(([wrong]) => wrong.test(words))?.[1];
      return why ? [{ path: relative(kit, path), line, text, why }] : [];
    }),
  );
}
