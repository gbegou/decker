// What only the real windows of decker Talk do, on Linux: a PDF opened from the system's box or dropped from another
// window, and two screens, with the presenter's view on one and the slides on the other.
// What it uses is in kit/apps/ui/smoke/person.mjs; how it runs, in driver.mjs.
//
// The screen of these runs is two screens for the system (`xrandr --setmonitor`). It has no window manager, which is
// who makes a window fill a screen: what is looked at is the screen each window is on, not its size.
//
//   npm run smoke                                        (in kit/apps/talk, after e2e/app.smoke.mjs)
//   node e2e/person.smoke.mjs screens --times 5          (one part, five times)

import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import * as desktop from "../../ui/smoke/desktop.mjs";
import { KEYS, onAScreen, processesOf, startApp, until } from "../../ui/smoke/driver.mjs";
import * as person from "../../ui/smoke/person.mjs";

const sample = fileURLToPath(new URL("../../../crates/decker-typeset/tests/samples/talk", import.meta.url));
const pdf = (name) => fileURLToPath(new URL(`pdf/${name}.pdf`, import.meta.url));

/** A PDF is chosen in the box, then another dropped on the start screen of a second run. */
async function files() {
  const shown = (screen) => `return document.querySelector('[data-screen=${screen}] img')?.naturalWidth > 0`;
  const app = await startApp("talk", []);
  try {
    await app.watch();
    await app.until("return document.querySelector('.start button') !== null", "the start screen");
    await person.fileBox(() => person.press(app, "ctrl+o"), null);
    await person.fileBox(() => person.press(app, "ctrl+o"), pdf("beamer"));
    await person.windowCalled("beamer — decker Talk");
    await app.until(shown("alone"), "the page of the PDF chosen");
    assert.deepEqual(await app.errors(), [], "no error in the page");
  } finally {
    await app.stop();
  }
  const other = await startApp("talk", []);
  try {
    await other.watch();
    await other.until("return document.querySelector('.start button') !== null", "the start screen");
    await person.drop(other, [pdf("deck")], ".start");
    await person.windowCalled("deck — decker Talk");
    await other.until(shown("alone"), "the page of the PDF dropped");
    assert.deepEqual(await other.errors(), [], "no error in the page");
  } finally {
    await other.stop();
  }
}

/** Two screens: the presenter's view on the main one, the slides on the other, and S swaps them. */
async function screens() {
  const app = await startApp("talk", [sample]);
  /** The screen each window is on, told by what its page shows. */
  const where = async () => {
    const found = {};
    for (const handle of await app.windows()) {
      await app.switchTo(handle);
      const kind = await app.run("return document.querySelector('[data-screen=audience]') ? 'audience' : document.querySelector('[data-screen=current]') ? 'presenter' : null");
      if (kind) found[kind] = { handle, screen: (await app.run("return screenX")) < 1600 ? "laptop" : "projector" };
    }
    return found;
  };
  const stand = (presenter, audience) =>
    until(async () => {
      const now = await where();
      return now.presenter?.screen === presenter && now.audience?.screen === audience ? now : null;
    }, `the presenter's view on the ${presenter}, the slides on the ${audience}`);
  try {
    const { presenter, audience } = await stand("laptop", "projector");
    // The system's own word for it, not the page's.
    const places = person.screenWindows().filter(({ title }) => title.includes("decker Talk")).map(person.placeOf);
    assert.deepEqual(places.map(({ x }) => x >= 1600).sort(), [false, true]);
    await app.switchTo(presenter.handle);
    const moment = (screen) => `document.querySelector('[data-screen=${screen}]')?.dataset.moment ?? null`;
    await app.until("return document.querySelector('[data-screen=current] img')?.naturalWidth > 0", "the slide");
    const first = await app.run(`return ${moment("current")}`);
    await app.press(KEYS.right);
    await app.until(`return (${moment("current")}) !== ${JSON.stringify(first)}`, "the next moment");
    const now = await app.run(`return ${moment("current")}`);
    await app.switchTo(audience.handle);
    await app.until(`return (${moment("audience")}) === ${JSON.stringify(now)}`, "the slides to follow");
    // The keys work whichever window has the keyboard, and after the swap too.
    const audienceWindow = () => person.screenWindows().find(({ title }) => title === "decker Talk");
    const pressedThere = async (key, wanted, title) => {
      person.toFront(audienceWindow());
      person.pressHere(key);
      await app.switchTo((await where()).presenter.handle);
      await app.until(`return ${wanted}`, title);
    };
    await pressedThere("Left", `(${moment("current")}) === ${JSON.stringify(first)}`, "the arrow pressed in the audience's window");
    await pressedThere("s", "true", "S pressed there");
    await stand("projector", "laptop");
    // Nothing is clicked: the presenter's window has the keyboard by itself.
    person.pressHere("Right");
    await app.switchTo((await where()).presenter.handle);
    await app.until(`return (${moment("current")}) === ${JSON.stringify(now)}`, "the arrow after the swap");
    // The audience's window goes with the presenter's.
    desktop.closeWindow("— decker Talk");
    await until(async () => processesOf(app).length === 0, "decker Talk to end");
    await app.leave();
  } catch (error) {
    await person.kill(app);
    throw error;
  }
}

if (process.platform !== "linux") {
  console.log("skipped: these steps are done on Linux only");
} else if (!onAScreen({ width: 3200 })) {
  // The files first: with two screens Talk opens two windows.
  await person.runParts({
    files,
    screens: async () => {
      assert.ok(person.twoScreens(), "the virtual screen is two screens");
      await screens();
    },
  });
}
