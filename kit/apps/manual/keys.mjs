// Writes the page of commands and keys of the user manual, `docs/manual/src/keys.md`, from
// the command tables of the apps, so that the manual cannot say another key than the apps.
//
//   npm run manual:keys               writes the page
//   npm run manual:keys -- --check    fails when the page is not up to date (check.mjs runs it)
//
// The tables are functions of the open document (`commandsOf(document, window)`), called here
// with stand-ins: only the names and the keys are read, no command is run. The order is that
// of the menus, read from the source of the windows (`Editor.svelte`).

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

/** The menus written in an `Editor.svelte`, as `[{ title, items }]`. */
async function menusOf(app, constant, parts) {
  const source = await readFile(join(apps, app, "src/Editor.svelte"), "utf8");
  const found = source.match(new RegExp(`const ${constant}: Menu\\[\\] = (\\[[\\s\\S]*?\\n  \\]);`));
  if (!found) throw new Error(`no list of menus named ${constant} in ${app}/src/Editor.svelte`);
  return new Function(...Object.keys(parts), `return ${found[1]};`)(...Object.values(parts));
}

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
  const { DIAGNOSIS_ITEMS } = await load("ui/src/diagnosis/commands.ts");
  const { TABLE_MENU } = await load("stage/src/tableCommands.ts");
  const { SPEAKER_KEYS } = await load("ui/src/talk/keys.ts");
  const parts = { DIAGNOSIS_ITEMS, TABLE_MENU, macros: null };

  /** The tables of an app: one for each menu, a line for each command. */
  const tables = async (app, constant) => {
    speakOfSlides(app === "stage");
    const { commandsOf } = await load(`${app}/src/commands.ts`);
    const commands = commandsOf(standIn, standIn);
    oneEach(app, commands.all());
    if (app === "stage") aboutSlides(commands.all(), say);
    return (await menusOf(app, constant, parts))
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
  text = `<!-- Written by kit/apps/manual/keys.mjs from the command tables of the apps. Do not edit it:
     run \`npm run manual:keys\` in kit/apps. -->

# Commands and keys

Every command of the three apps, menu by menu, with its keys. In an app, **F1** shows the keys,
and **Ctrl+Shift+P** in Write and Stage finds a command by its name. On a Mac, read **⌘** for
Ctrl and **⌥** for Alt.

## decker Write

${await tables("write", "documentMenus")}
## decker Stage

${await tables("stage", "menus")}
## decker Talk

These keys work in the window of the speaker and in that of the audience, so a clicker works too.

| Keys | What they do |
|---|---|
${speaker}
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
