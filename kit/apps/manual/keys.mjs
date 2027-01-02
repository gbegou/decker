// Writes the page of commands and keys of the user manual, `docs/manual/src/keys.md`, from
// the command tables of the apps, so that the manual cannot say another key than the apps.
//
//   npm run manual:keys               writes the page
//   npm run manual:keys -- --check    fails when the page is not up to date (check.mjs runs it)
//
// The tables are functions of the open document (`commandsOf(document, window)`), called here
// with stand-ins: only the names and the keys are read, no command is run. The order is that
// of the menus (`menus.ts` of each app).

import { readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { createServer } from "vite";

const apps = fileURLToPath(new URL("..", import.meta.url));
const page = join(apps, "../../docs/manual/src/keys.md");

/** Stands for any object of the app: whatever is read of it or called on it is another one. */
const standIn = new Proxy(function () {}, {
  get: (_, name) => (name === Symbol.toPrimitive ? () => "" : name === Symbol.iterator ? [][Symbol.iterator] : standIn),
  apply: () => standIn,
});

/** Fails when two commands of an app have the same keys: only the first would ever run. */
function oneEach(app, commands) {
  const taken = new Map();
  for (const { id, shortcut, also = [] } of commands) {
    for (const keys of [shortcut, ...also].filter(Boolean)) {
      if (taken.has(keys)) throw new Error(`${app}: ${keys} is both ${taken.get(keys)} and ${id}`);
      taken.set(keys, id);
    }
  }
}

/**
 * Fails when Stage explains a command by what it does to "the document": the text needs its own
 * form in `ui/src/words/presentation.ts`. Opening a folder is about both.
 */
function aboutSlides(commands, say) {
  const wrong = commands.filter(({ id }) => id !== "openFolder" && /document/i.test(say(`${id}.help`)));
  if (wrong.length > 0) throw new Error(`stage: these texts speak of a document: ${wrong.map(({ id }) => id).join(", ")}`);
}

/** A cell of a table: a bar would end it. */
const cell = (text) => text.replaceAll("|", "\\|");

// A server of the front end, only to read its TypeScript files; it listens to nothing.
const server = await createServer({
  root: join(apps, "write"),
  logLevel: "error",
  server: { middlewareMode: true, hmr: false, ws: false },
  optimizeDeps: { noDiscovery: true, include: [] },
});
const load = (file) => server.ssrLoadModule(join(apps, file));
let text;
try {
  const { say, speakOfSlides } = await load("ui/src/words/words.ts");
  const { shownShortcut } = await load("ui/src/commands/shortcut.ts");
  const { SPEAKER_KEYS } = await load("ui/src/talk/keys.ts");
  /** The tables of an app: one for each menu, a line for each command. */
  const tables = async (app, menus) => {
    speakOfSlides(app === "stage");
    const { commandsOf } = await load(`${app}/src/commands.ts`);
    const commands = commandsOf(standIn, standIn);
    oneEach(app, commands.all());
    if (app === "stage") aboutSlides(commands.all(), say);
    return (await load(`${app}/src/menus.ts`))[menus](standIn)
      .map(({ title, items }) => {
        const lines = items
          .filter((id) => id !== "|")
          .map((id) => {
            const { shortcut } = commands.get(id);
            const keys = shortcut ? `\`${shownShortcut(shortcut, false)}\`` : "";
            return `| ${cell(say(id))} | ${keys} | ${cell(say(`${id}.help`))} |`;
          });
        return `### ${say(title)}\n\n| Command | Keys | What it does |\n|---|---|---|\n${lines.join("\n")}\n`;
      })
      .join("\n");
  };

  const speaker = SPEAKER_KEYS.map(({ keys, does }) => `| ${cell(keys)} | ${cell(say(does))} |`).join("\n");
  const { keysOf } = await load("library/src/keys.ts");
  const library = keysOf("Bibliography")
    .map(([name, keys]) => `| \`${shownShortcut(keys, false)}\` | ${cell(say(`manager.key.${name}`))} |`)
    .join("\n");
  text = `<!-- Written by kit/apps/manual/keys.mjs from the apps' own command tables. Do not edit it:
     run \`npm run manual:keys\` in kit/apps. -->

# Commands and keys

Here is every command in decker Write and decker Stage, menu by menu, with its keys. The keys for decker Talk
and decker Library follow.

You can also look these up in the apps: press **F1** for the keys or, in Write and Stage, **Ctrl+Shift+P** to
find a command by name. On a Mac, read **⌘** for Ctrl and **⌥** for Alt.

## decker Write

${await tables("write", "documentMenus")}
## decker Stage

${await tables("stage", "menusOf")}
## decker Talk

These keys work in both the presenter's window and the audience window, so a clicker works too.

| Keys | What they do |
|---|---|
${speaker}

## decker Library

These keys are for the bibliography. The notations and pictures windows have **Open file**, **Undo, redo**, **Help** and
**Close window** too. With notations, you can also use **Settings**, and with pictures, **Search**.

| Keys | What they do |
|---|---|
${library}
`;
} finally {
  await server.close();
}

if (process.argv.includes("--check")) {
  const written = (await readFile(page, "utf8").catch(() => "")).replaceAll("\r\n", "\n");
  if (written !== text) {
    console.error("docs/manual/src/keys.md is not up to date: run `npm run manual:keys` in kit/apps");
    process.exit(1);
  }
} else {
  await writeFile(page, text);
}
process.exit(0);
