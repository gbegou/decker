// Walks through the four apps and takes a picture of every state worth judging, so that
// the looks can be compared before and after a change. Nothing is checked: a person looks.
//
//   node looks/walk.mjs <folder for the pictures> [--apps write,stage,talk,library]
//                       [--views light,dark,tiny,…] [--only words] [--contrast] [--measure] [--way]
//
// Run it in kit/apps, after `cargo build -p decker`. DECKER_CHROMIUM names the browser,
// as for the end-to-end tests. `--only` keeps the scenes whose name contains one of the
// words (separated by commas). The views are in `rig.mjs`; in `long` the words are as long as German ones,
// in `french` they are those of `languages/fr.po`.
// `--contrast` also says what has too little of it (`contrast.mjs`), `--measure` what is cut, covered or
// small, and `--way` what is wrong on the way through the last state of each scene with Tab
// (`measure.mjs`). A step that fails is told and the walk goes on. Write the pictures outside the
// repository.

import { mkdir, readFile } from "node:fs/promises";
import { join } from "node:path";
import { load } from "../words/load.mjs";
import { start, VIEWS } from "./rig.mjs";
import { weakOf } from "./contrast.mjs";
import { badOf, lengthened, translated, translationOf, wayOf, wordsOf } from "./measure.mjs";
import { libraryScenes } from "./library.mjs";
import { stageScenes } from "./stage.mjs";
import { talkScenes } from "./talk.mjs";
import { writeScenes } from "./write.mjs";

const [folder, ...rest] = process.argv.slice(2);
if (!folder) {
  console.error("usage: node looks/walk.mjs <folder> [--apps a,b] [--views a,b] [--only words]");
  process.exit(2);
}
/** The value of an option, as a list. */
function option(name, usual) {
  const at = rest.indexOf(`--${name}`);
  return at < 0 ? usual : rest[at + 1].split(",");
}
const names = option("apps", ["write", "stage", "talk", "library"]);
const views = option("views", ["light", "dark"]);
const only = option("only", null);
/** What was found too weak, with the picture where it was seen first. */
const weak = rest.includes("--contrast") ? new Map() : null;
/** What else was found wrong, with the views and the picture where it was seen first. */
const bad = new Map();
const [{ en }, { readPo }] = await load("en.ts", "po.ts");
const words = wordsOf(en);
const french = translationOf(readPo(await readFile(new URL("../ui/src/words/languages/fr.po", import.meta.url), "utf8")));
/** Does something in the words of a view. */
const inWordsOf = (view, page, act) => (view.long ? lengthened(page, words, act) : view.french ? translated(page, french, act) : act());
const scenes = { write: writeScenes, stage: stageScenes, talk: talkScenes, library: libraryScenes };

/** Keeps what was found, each once. */
function note(found, view, where) {
  for (const one of found) {
    if (!bad.has(one)) bad.set(one, { views: new Set(), where });
    bad.get(one).views.add(view);
  }
}

const rig = await start(names);
let failed = 0;
for (const app of names) {
  for (const view of views) {
    const into = join(folder, view);
    await mkdir(into, { recursive: true });
    for (const [name, scene] of Object.entries(scenes[app])) {
      if (only && !only.some((word) => `${app}-${name}`.includes(word))) continue;
      let count = 0;
      let page = null;
      /** Takes a picture once the window has settled. */
      const shot = async (label, target = page) => {
        await target.waitForTimeout(350);
        count += 1;
        for (const found of weak ? await weakOf(target) : []) {
          if (!weak.has(`${view} ${found}`)) weak.set(`${view} ${found}`, `${app}-${name} ${label}`);
        }
        const picture = async () => {
          if (rest.includes("--measure")) note(await badOf(target), view, `${app}-${name} ${label}`);
          await target.screenshot({ path: join(into, `${app}-${name}-${String(count).padStart(2, "0")}-${label}.png`) });
        };
        // A title of the bar that grows would come under the pointer, and open its own menu.
        if ((VIEWS[view].long || VIEWS[view].french) && (await target.locator(".menus .list").count()) > 0) await target.mouse.move(VIEWS[view].width - 5, VIEWS[view].height - 5);
        await inWordsOf(VIEWS[view], target, picture);
      };
      const open = async (path, stored) => (page = await rig.page(app, view, path, stored));
      /** A step that may fail without stopping the scene. */
      const step = async (label, act) => {
        try {
          await act();
          await shot(label);
        } catch (error) {
          failed += 1;
          console.error(`  ${view} ${app}-${name} ${label}: ${error.message.split("\n").slice(0, 3).join(" | ")}`);
          await page?.keyboard.press("Escape").catch(() => {});
        }
      };
      try {
        await scene({ rig, open, shot, step, view });
      } catch (error) {
        failed += 1;
        console.error(`  ${view} ${app}-${name}: ${error.message.split("\n")[0]}`);
      }
      if (rest.includes("--way") && page) note(await wayOf(page).catch(() => []), view, `${app}-${name}`);
      await page?.context().close();
      console.log(`${view} ${app}-${name}: ${count} pictures`);
    }
  }
}
await rig.stop();
for (const [found, where] of weak ?? []) console.log(`WEAK ${found} (${where})`);
for (const [found, { views, where }] of [...bad].sort()) console.log(`BAD ${found} (${[...views].join(", ")}; ${where})`);
console.log(failed === 0 ? "done" : `done, ${failed} steps failed`);
process.exit(0);
