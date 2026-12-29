// Every shortcut of an editor, pressed on a slow machine with letters right after it: when it opens a box, a menu or a
// field, no letter may go in the text behind. The shortcuts are read in the sources of the commands, so a new one is
// tried too, whatever its name is and whatever it says of itself (`opens` in `ui/src/commands/registry.ts`).

import { readFile, readdir } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { slowly } from "./fields.mjs";

const apps = fileURLToPath(new URL("../..", import.meta.url));

/** The letters typed after each shortcut. */
const LETTERS = "zq";

/** The shortcuts written in the commands of an app ("write", "stage"), as Playwright says them. */
async function shortcutsOf(app) {
  const folder = `${apps}/${app}/src/`;
  const files = (await readdir(folder)).filter((name) => /ommands\.ts$/.test(name) && !name.startsWith("drawing")).map((name) => folder + name);
  const sources = await Promise.all([...files, `${apps}/ui/src/commands/format.ts`].map((file) => readFile(file, "utf8")));
  const found = sources.flatMap((source) => [...source.matchAll(/"((?:Mod\+|Shift\+F|F)(?:[A-Z][a-z]\w+|Alt\+|Shift\+)*(?:[^"\s]{1,2}|[A-Z]\w+))"/g)]);
  return [...new Set(found.map((one) => one[1].replace("Mod", "Control").replace("\\\\", "\\")))];
}

/** Notes what the page sends to the session, for `typedInText`. Called before the page loads; the answers come late. */
export async function noting(page) {
  await slowly(page);
  await page.addInitScript(() => {
    const send = WebSocket.prototype.send;
    window.sent = [];
    WebSocket.prototype.send = function (message) {
      window.sent.push(String(message));
      send.call(this, message);
    };
  });
}

/** Presses a shortcut and letters at once. Gives what was wrong, `null` when nothing was: what opened has the letters. */
async function letterLost(page, shortcut) {
  // The windows of the system are answered by the browser: nothing is chosen.
  page.on("dialog", (dialog) => void dialog.dismiss().catch(() => {}));
  await page.keyboard.press(shortcut);
  await page.keyboard.type(LETTERS);
  await page.waitForTimeout(1500);
  return page.evaluate((letters) => {
    const at = document.activeElement;
    const box = at?.closest("[role=dialog], [role=alertdialog], [role=menu], [role=search]");
    const field = at?.matches("input, textarea, select") && !at.matches("textarea.field");
    const inText = window.sent.some((one) => new RegExp(`"type":"Type","value":"[${letters}]`).test(one));
    return (box || field) && inText ? `opens ${box?.getAttribute("role") ?? at.outerHTML.slice(0, 80)}, and the letters are in the text` : null;
  }, LETTERS);
}

/** Tries each shortcut of an app on a page of its own, a few at a time; `opened` gives a page ready to type in. Gives what is wrong. */
export async function lettersLost(app, opened) {
  const [left, wrong] = [await shortcutsOf(app), []];
  const some = async () => {
    for (let shortcut = left.shift(); shortcut; shortcut = left.shift()) {
      const page = await opened();
      const lost = await letterLost(page, shortcut);
      if (lost) wrong.push(`${shortcut} ${lost}`);
      await page.close();
    }
  };
  await Promise.all(Array.from({ length: 3 }, some));
  return wrong;
}
