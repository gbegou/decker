// Walks through the four apps and takes a picture of every state worth judging, so that
// the looks can be compared before and after a change. Nothing is checked: a person looks.
//
//   node looks/walk.mjs <folder for the pictures> [--apps write,stage,talk,library]
//                       [--views light,dark,tiny,small,large,largedark,fine,finedark] [--only words] [--contrast]
//
// Run it in kit/apps, after `cargo build -p decker`. DECKER_CHROMIUM names the browser,
// as for the end-to-end tests. `--only` keeps the scenes whose name contains one of the
// words (separated by commas). `--contrast` also says what has too little of it (`contrast.mjs`). A step that fails is told and the walk goes on. Write the
// pictures outside the repository.

import { mkdir } from "node:fs/promises";
import { join } from "node:path";
import { start } from "./rig.mjs";
import { weakOf } from "./contrast.mjs";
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
const scenes = { write: writeScenes, stage: stageScenes, talk: talkScenes, library: libraryScenes };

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
        await target.screenshot({ path: join(into, `${app}-${name}-${String(count).padStart(2, "0")}-${label}.png`) });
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
      await page?.context().close();
      console.log(`${view} ${app}-${name}: ${count} pictures`);
    }
  }
}
await rig.stop();
for (const [found, where] of weak ?? []) console.log(`WEAK ${found} (${where})`);
console.log(failed === 0 ? "done" : `done, ${failed} steps failed`);
process.exit(0);
