// Checks the links of the documentation: every relative link of the Markdown pages leads to a
// file, every `#anchor` to a heading, every picture is there, every page of the manual is in its
// table of contents, and no picture of the manual is unused. A file of the code named between
// backquotes (`decker-session/src/worker.rs`) must exist too: pages go stale that way first.
// Last, the manual's prose has no "the X of the Y" chains (section 11 of docs/dev/wording.md).
//
//   node check-docs.mjs        (in kit/; `check.mjs` runs it)
//
// Plain Node, no package. Links to the web are not followed: a check must not need a network.

import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const kit = dirname(fileURLToPath(import.meta.url));
const root = dirname(kit);
const manual = join(root, "docs", "manual", "src");

/** The Markdown pages of a folder and of those inside it. */
function pages(folder) {
  return readdirSync(folder, { withFileTypes: true }).flatMap((entry) => {
    const path = join(folder, entry.name);
    if (entry.isDirectory()) return entry.name === "book" ? [] : pages(path);
    return entry.name.endsWith(".md") ? [path] : [];
  });
}

/** The text of a page without its code, where brackets are not links. */
function prose(path) {
  return readFileSync(path, "utf8")
    .replace(/^( *)(```+|~~~+)[^\n]*\n[\s\S]*?^\1\2 *$/gm, "")
    .replace(/(`+)[^`][\s\S]*?\1/g, (code) => code.replace(/[[\]()]/g, " "));
}

/** The anchors of the headings of a page, made as GitHub and mdBook make them. */
function anchors(path) {
  const seen = new Map();
  const found = new Set();
  const text = readFileSync(path, "utf8").replace(/^( *)(```+|~~~+)[^\n]*\n[\s\S]*?^\1\2 *$/gm, "");
  for (const [, heading] of text.matchAll(/^#{1,6} +(.+?) *#*$/gm)) {
    const words = heading.replace(/\[([^\]]*)\]\([^)]*\)/g, "$1").toLowerCase();
    const name = words.replace(/[^\p{L}\p{N}_\- ]/gu, "").replace(/ /g, "-");
    const count = seen.get(name) ?? 0;
    seen.set(name, count + 1);
    found.add(count === 0 ? name : `${name}-${count}`);
  }
  return found;
}

/** Every file of the repository, as a path with `/`, without what is built or downloaded. */
function files(folder) {
  const skipped = new Set([".git", ".claude", "node_modules", "target", "dist", "__pycache__"]);
  return readdirSync(folder, { withFileTypes: true }).flatMap((entry) => {
    if (skipped.has(entry.name)) return [];
    const path = join(folder, entry.name);
    return entry.isDirectory() ? files(path) : [`/${relative(root, path).replaceAll("\\", "/")}`];
  });
}

/** Pages about the code as it was or as it was to be: the files they name may be gone. */
const PAST = /docs\/dev\/(history|parity|language|python)\.md$|\/audits\/|docs\/design\/audit/;

/** Names that stand for a file the reader makes, for the Typst files of a document, or for one of Typst itself. */
const EXAMPLES = /(^|\/)(my-?\w*|name|xx)\.[\w.]+$|^\/?\w+\.typ$|^typst\//;

/** The files of the code that a page names between backquotes: `a/{b,c}.rs` is two. */
function named(path) {
  const words = [...readFileSync(path, "utf8").matchAll(/`([\w@./{},-]+\.(?:rs|ts|svelte|mjs|py|typ|css|sh|ps1|nsi))`/g)];
  return words.flatMap(([, word]) => {
    const [, before, choices, after] = /^([^{]*)\{([^}]*)\}(.*)$/.exec(word) ?? [];
    return choices ? choices.split(",").map((choice) => before + choice + after) : [word];
  });
}

const checked = [
  join(root, "README.md"),
  join(root, "branding", "README.md"),
  ...pages(join(root, "docs", "dev")),
  ...pages(join(root, "docs", "design")),
  ...pages(join(root, "docs", "manual")),
  ...["README.md", "apps/README.md", "apps/manual/README.md", "python/README.md"].map((page) => join(kit, page)),
].filter((path) => existsSync(path));

// ---- "The X of the Y" in the manual ----
//
// "The settings of the document" reads as machine-made; a person writes "the document's settings".
// The check finds two patterns, and lets a phrase through only when it is on the list below.

/** Phrases with "of" that are good English. To accept another, add it here with the reason. */
const ACCEPTED_OF = {
  "top of": "a part of something",
  "bottom of": "a part of something",
  "middle of": "a part of something",
  "end of": "a part of something",
  "start of": "a part of something",
  "rest of": "a quantity",
  "one of": "a quantity",
  "instead of": "a preposition, not a chain",
};

/** Pages the check does not read. */
const NOT_READ_FOR_OF = {
  "keys.md": "made by a program (npm run manual:keys) from the texts of the interface",
};

/** Pages still to be rewritten. Take a page off once it is done; the list goes when it is empty. */
const NOT_REWRITTEN = [
  "index.md",
  "install.md",
  "first-talk.md",
  "write/writing.md",
  "write/formulas.md",
  "write/figures.md",
  "write/references.md",
  "write/bibliography.md",
  "write/notations.md",
  "write/languages.md",
  "write/review.md",
  "write/chapters.md",
  "write/layout.md",
  "write/export.md",
  "write/import.md",
  "write/typst.md",
  "stage/slides.md",
  "stage/elements.md",
  "stage/arranging.md",
  "stage/builds.md",
  "stage/layouts.md",
  "stage/reuse.md",
  "stage/outputs.md",
  "talk/presenting.md",
  "talk/pen.md",
  "talk/pdf.md",
  "library/bibliography.md",
  "library/notations.md",
  "macros.md",
  "python.md",
  "command-line.md",
  "assistant.md",
  "trouble.md",
];

/** A word, and the patterns: "the [one to three words] of the/a/its… word", and "of [one to three words] of". */
const WORD = String.raw`[\p{L}\d'’-]+`;
const OF_CHAINS = [
  new RegExp(String.raw`\bthe(?:\s+${WORD}){1,3}\s+of\s+(?:the|an?|its|their|your|this|that)\s+${WORD}`, "giu"),
  new RegExp(String.raw`\bof(?:\s+${WORD}){1,3}\s+of\b`, "giu"),
];

/** The chains of a page, each with its line: `12: "the settings of the document"`. */
function ofChains(path) {
  // Blocks of code go, but their line breaks stay, so that the line numbers are right.
  // Then what Markdown adds around words goes: where links lead, brackets, stars, backquotes.
  const text = readFileSync(path, "utf8")
    .replace(/^( *)(```+|~~~+)[^\n]*\n[\s\S]*?^\1\2 *$/gm, (code) => code.replace(/[^\n]/g, ""))
    .replace(/\]\([^)\n]*\)/g, "]")
    .replace(/[[\]*`]/g, "");
  return OF_CHAINS.flatMap((pattern) => [...text.matchAll(pattern)])
    .map((match) => ({ line: text.slice(0, match.index).split("\n").length, words: match[0].replace(/\s+/g, " ") }))
    .filter(({ words }) => !Object.keys(ACCEPTED_OF).some((phrase) => ` ${words.toLowerCase()} `.includes(` ${phrase} `)))
    .map(({ line, words }) => `${line}: "${words}"`);
}

const wrong = [];
const known = files(root);
const reached = new Set();
let links = 0;
for (const page of checked) {
  const text = prose(page);
  const targets = [
    ...[...text.matchAll(/\]\(\s*<?([^)\s>]+)>?(?:\s+"[^"]*")?\s*\)/g)].map((match) => match[1]),
    ...[...text.matchAll(/<(?:img|a)\b[^>]*?\b(?:src|href)="([^"]+)"/g)].map((match) => match[1]),
  ];
  for (const target of targets) {
    if (/^[a-z][a-z0-9+.-]*:/i.test(target)) continue;
    links += 1;
    const [file, anchor] = target.split("#");
    const path = file ? resolve(dirname(page), decodeURIComponent(file)) : page;
    const where = `${relative(root, page)}: ${target}`;
    if (!existsSync(path)) wrong.push(`${where}: there is no such file`);
    else {
      reached.add(path);
      if (anchor && path.endsWith(".md") && !anchors(path).has(anchor)) wrong.push(`${where}: no heading has this name`);
    }
  }
}

// A page names a file from where its reader stands (`src/lib.rs`, `ui/src/keys.ts`): the end of a path is enough.
for (const page of checked.filter((path) => !PAST.test(path.replaceAll("\\", "/")))) {
  for (const name of new Set(named(page))) {
    const end = `/${name.replace(/^(\.\.?\/)+/, "")}`;
    if (!EXAMPLES.test(name) && !known.some((path) => path.endsWith(end))) wrong.push(`${relative(root, page)}: \`${name}\`: no file has this name`);
  }
}

// The manual is a book: a page that its table of contents forgets cannot be reached.
const contents = readFileSync(join(manual, "SUMMARY.md"), "utf8");
for (const page of pages(manual)) {
  const name = relative(manual, page).replaceAll("\\", "/");
  if (name !== "SUMMARY.md" && !contents.includes(`(${name})`)) wrong.push(`docs/manual/src/${name}: not in SUMMARY.md`);
}
for (const picture of readdirSync(join(manual, "images"))) {
  const path = join(manual, "images", picture);
  if (statSync(path).isFile() && !reached.has(path)) wrong.push(`docs/manual/src/images/${picture}: no page shows it`);
}

for (const page of pages(manual)) {
  const name = relative(manual, page).replaceAll("\\", "/");
  if (name in NOT_READ_FOR_OF || NOT_REWRITTEN.includes(name)) continue;
  for (const chain of ofChains(page)) wrong.push(`docs/manual/src/${name}:${chain}: say it without "of" (docs/dev/wording.md, section 11)`);
}

if (wrong.length > 0) {
  console.error(wrong.join("\n"));
  console.error(`${wrong.length} thing(s) to correct in the documentation.`);
  process.exit(1);
}
console.log(`${checked.length} pages, ${links} links: all lead somewhere, and the files named are there.`);
