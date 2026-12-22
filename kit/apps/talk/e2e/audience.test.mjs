// What the audience's window of decker Talk shows besides the moment: slides that push,
// videos (inside a group too, served by `decker serve` from the
// presentation's folder only), and the speaker's pointer.
//
// The copy of the sample is that of talk.test.mjs (see harness.mjs): slide 1; slide 2
// with two clicks, the first fading in over 0.3 s; slide 3 in the handout only, then a
// draft, both skipped; slide 4, last.

import assert from "node:assert/strict";
import { mkdir, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** Opens the audience's window from the presenter's bar, and gives its page. */
async function openAudience(page) {
  const [audience] = await Promise.all([page.waitForEvent("popup"), page.locator("[data-command=openAudience]").click()]);
  audience.on("pageerror", (error) => {
    throw error;
  });
  await audience.waitForSelector("[data-screen=audience] img");
  return audience;
}

/** The moment a screen shows, as "slide:click". */
const momentOf = (page, name) => page.locator(`[data-screen=${name}]`).getAttribute("data-moment");

/** Presses a key in the presenter's window and waits until the audience shows the same moment. */
async function pressAndFollow(page, audience, key) {
  const before = await momentOf(page, "current");
  await page.keyboard.press(key);
  await until(async () => (await momentOf(page, "current")) !== before, `the moment after ${key}`);
  const now = await momentOf(page, "current");
  await until(async () => (await momentOf(audience, "audience")) === now, "the audience to follow");
}

/** The last slide comes in by pushing, slowly, and holds a group with a video. */
async function pushingWithVideo(folder, toml) {
  await mkdir(join(folder, "clips"));
  await writeFile(join(folder, "clips", "tide clip.webm"), "not really a video");
  const group = `
[[slides.elements]]
type = "group"
rect = [500.0, 200.0, 400.0, 200.0]

[[slides.elements.elements]]
type = "video"
rect = [0.0, 0.0, 1.0, 1.0]
source = "clips/tide clip.webm"
`;
  return toml.replace('transition = "Fade"\ntransition_duration = 0.4', 'transition = "Push"\ntransition_duration = 3.0') + group;
}

test("a slide with builds is shown in layers, and a slide that pushes comes in from the right", async () => {
  const { page } = await rig.open(1, pushingWithVideo);
  const audience = await openAudience(page);
  await pressAndFollow(page, audience, "ArrowRight");
  await pressAndFollow(page, audience, "ArrowRight");
  // Slide 2 has builds: its pictures stay from click to click (builds.test.mjs plays them).
  await audience.waitForSelector("[data-screen=audience] [data-layers='1']", { state: "attached" });
  await pressAndFollow(page, audience, "End");
  await audience.waitForSelector("[data-screen=audience] [data-coming=push]");
  // The slide before leaves to the left while the new one comes in.
  assert.ok((await audience.locator("[data-screen=audience] .leaving").count()) >= 1);
});

test("a video inside a group plays from decker serve, which gives only the presentation's files", async () => {
  const { page, servePort } = await rig.open(1, pushingWithVideo);
  const audience = await openAudience(page);
  await page.keyboard.press("End");
  const video = audience.locator("[data-screen=audience] video");
  await video.waitFor({ state: "attached" });
  const source = await video.getAttribute("src");
  assert.match(source, new RegExp(`^http://127\\.0\\.0\\.1:${servePort}/media/\\d+/clips/tide%20clip\\.webm$`));
  const served = await fetch(source);
  assert.equal(served.status, 200);
  assert.equal(await served.text(), "not really a video");
  const outside = await fetch(source.replace("clips/tide%20clip.webm", "..%2F..%2F..%2F..%2F..%2Fetc%2Fhostname"));
  assert.equal(outside.status, 404);
});

test("the speaker points with the pointer turned on, or while L is held", async () => {
  const { page } = await rig.open();
  const audience = await openAudience(page);
  const box = await page.locator("[data-screen=current] [data-slide]").boundingBox();
  const middle = async () => page.mouse.move(box.x + box.width / 2, box.y + box.height / 4);
  const dot = audience.locator("[data-screen=audience] [data-pointer]");

  // A short press of L takes the laser; another puts it down.
  await page.keyboard.press("l");
  await middle();
  await dot.waitFor();
  assert.equal(await dot.evaluate((element) => element.style.left), "50%");
  assert.equal(await dot.evaluate((element) => element.style.top), "25%");
  await page.keyboard.press("l");
  await dot.waitFor({ state: "detached" });

  await middle();
  await page.keyboard.down("l");
  await page.mouse.move(box.x + box.width / 4, box.y + box.height / 2);
  // The dot shows at once where the mouse was, then follows it.
  await until(async () => (await dot.count()) === 1 && (await dot.evaluate((element) => element.style.left)) === "25%", "the dot moved");
  await page.keyboard.up("l");
  await dot.waitFor({ state: "detached" });
});
