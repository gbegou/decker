// Checks the words of the interface against the rules of docs/dev/wording.md.
//
//   npm run words:check               fails on a text that breaks a rule (check.mjs runs it)
//   npm run words:check -- --count    how many texts break each rule, exceptions included
//   npm run words:check -- --read     lists the hints and messages, for a person to read
//
// It also fails on a text written in the code of the interface instead of the table, and on
// the spelling and the terms of the texts of the Rust and Python code (outside.mjs).
//
// The rules are in ui/src/words/rules.ts, the exceptions in ui/src/words/exceptions.ts.

import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { createServer } from "vite";
import { hardCoded, misworded } from "./outside.mjs";

const apps = fileURLToPath(new URL("..", import.meta.url));

/** Loads TypeScript files of the front end, with a server that listens to nothing. */
async function load(...files) {
  const server = await createServer({
    root: join(apps, "write"),
    logLevel: "error",
    server: { middlewareMode: true, hmr: false, ws: false },
    optimizeDeps: { noDiscovery: true, include: [] },
  });
  try {
    return await Promise.all(files.map((file) => server.ssrLoadModule(join(apps, "ui/src/words", file))));
  } finally {
    await server.close();
  }
}

const [{ en, parts }, { rules, violations }, { exceptions }] = await load("en.ts", "rules.ts", "exceptions.ts");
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

/** Prints what is wrong; the exit code says whether something is. */
function check() {
  const wrong = found.filter((one) => !allowed(one));
  for (const { name, rule, text, why } of wrong) console.error(`${name}: “${text}”\n    ${rule}: ${why}`);
  for (const entry of idle()) console.error(`exceptions.ts: “${entry}” is not needed any more`);
  const coded = hardCoded(apps, (text) => text in en);
  for (const { path, line, text } of coded) console.error(`${path}:${line}: “${text}”\n    written in the code: name it in ui/src/words/ and use say()`);
  const outside = misworded(apps, rules.spelling);
  for (const { path, line, text, why } of outside) console.error(`${path}:${line}: “${text}”\n    ${why}`);
  if (wrong.length + idle().length + coded.length + outside.length === 0) return 0;
  console.error(`\nThe rules are in docs/dev/wording.md; a text that must break one is named in ui/src/words/exceptions.ts, with the reason.`);
  return 1;
}

// The exit code is set rather than `process.exit` called: that would cut a long list short in a pipe.
if (process.argv.includes("--count")) count();
else if (process.argv.includes("--read")) read();
else process.exitCode = check();
