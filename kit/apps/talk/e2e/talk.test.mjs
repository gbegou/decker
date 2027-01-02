// decker Talk from end to end: the presenter's window and the audience's, in a browser
// against `decker serve`.
//
// Every test opens a fresh copy of the sample presentation
// (kit/crates/decker-typeset/tests/samples/talk) changed by the harness: the first
// slide has notes, the second two clicks, the third is in the handout only, a draft
// follows, and a fourth slide comes in with a fade. So the talk is slide 1; slide 2 at
// clicks 0, 1, 2; then slide 4, which the presenter numbers 3 of 3: talk numbers.

import assert from "node:assert/strict";
import { mkdir } from "node:fs/promises";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** Where screenshots go, when asked for (`DECKER_SHOTS=/some/folder`). */
const shots = process.env.DECKER_SHOTS;

/** The moment a screen shows, as "slide:click" (empty while none). */
const momentOf = (page, name) => page.locator(`[data-screen=${name}]`).getAttribute("data-moment");

/** The place the presenter reads: "Slide 2 of 3 · click 1 of 2". */
const placeOf = async (page) => (await page.locator("[data-place]").innerText()).replace(/\s+/g, " ").trim();

/** Presses a key and waits until the current screen shows another moment than before. */
async function press(page, key) {
  const before = await momentOf(page, "current");
  await page.keyboard.press(key);
  await until(async () => (await momentOf(page, "current")) !== before, `the moment after ${key}`);
  return momentOf(page, "current");
}

/**
 * Waits until the audience sees what the presenter does, and the presenter's own screen shows another moment than
 * `before`. The place the presenter reads changes at the key, the slide on each screen once its picture has come:
 * so both screens are read each time, and neither is taken for the end of the move.
 */
const bothLeft = (page, audience, before, what) =>
  until(async () => {
    const now = await momentOf(page, "current");
    return now !== before && (await momentOf(audience, "audience")) === now ? now : null;
  }, what);

/** Waits until the place reads as given. */
const placeIs = (page, wanted) => until(async () => (await placeOf(page)) === wanted, `the place "${wanted}"`);

/** Opens the audience's window from the presenter's bar, and gives its page. */
async function openAudience(page) {
  const [audience] = await Promise.all([page.waitForEvent("popup"), page.locator("[data-command=openAudience]").click()]);
  audience.on("pageerror", (error) => {
    throw error;
  });
  await audience.waitForSelector("[data-screen=audience] img");
  return audience;
}

test("the presenter sees the slide, what comes next, the notes and where the talk is", async () => {
  const { page } = await rig.open(shots ? 2 : 1);
  await placeIs(page, "Slide 1 of 3");
  const current = await momentOf(page, "current");
  assert.match(current, /^\d+:0$/);
  await page.waitForSelector("[data-screen=next] img");
  const next = await momentOf(page, "next");
  assert.notEqual(next.split(":")[0], current.split(":")[0], "the next moment is the next slide");
  assert.match(await page.locator("[data-speaker-notes]").innerText(), /Start with the photograph\./);
  // The strip holds the three slides of the talk: the handout's slide and the draft left out.
  assert.equal(await page.locator("[data-strip-slide]").count(), 3);
  if (shots) {
    await mkdir(shots, { recursive: true });
    await page.screenshot({ path: join(shots, "presenter.png") });
  }
});

test("going on shows each click, then the next slide; the handout's slide and the draft are skipped", async () => {
  const { page } = await rig.open();
  const first = await momentOf(page, "current");
  const second = await press(page, "ArrowRight");
  assert.match(second, /:0$/);
  await placeIs(page, "Slide 2 of 3 · click 0 of 2");
  assert.equal(await press(page, " "), second.replace(/:0$/, ":1"));
  assert.equal(await press(page, "PageDown"), second.replace(/:0$/, ":2"));
  await placeIs(page, "Slide 2 of 3 · click 2 of 2");
  const last = await press(page, "ArrowRight");
  await placeIs(page, "Slide 3 of 3");
  // Three slides were shown, the two others never: ids are given in order (with the
  // elements' between them), so the last is not the one right after the second.
  const ids = [first, second, last].map((moment) => Number(moment.split(":")[0]));
  assert.equal(new Set(ids).size, 3);
  assert.notEqual(ids[2], ids[1] + 1);
  // The strip numbers the slides of the talk: the last is 3.
  assert.equal(await page.locator("[data-strip-slide]").last().getAttribute("data-strip-slide"), "3");
  await page.waitForSelector("[data-end]");
  // Back goes to the last click of the slide before; Home and End go to the ends.
  assert.equal(await press(page, "ArrowLeft"), second.replace(/:0$/, ":2"));
  assert.equal(await press(page, "Home"), first);
  assert.equal(await press(page, "End"), last);
});

test("a slide is reached by its number and Enter, or by the strip", async () => {
  const { page } = await rig.open();
  await page.keyboard.press("3");
  await page.waitForSelector("[data-typed]");
  await page.keyboard.press("Enter");
  await placeIs(page, "Slide 3 of 3");
  await page.keyboard.press("2");
  await page.keyboard.press("Enter");
  await placeIs(page, "Slide 2 of 3 · click 0 of 2");
  // A number no slide has changes nothing.
  await page.keyboard.press("9");
  await page.keyboard.press("Enter");
  await placeIs(page, "Slide 2 of 3 · click 0 of 2");
  await page.locator("[data-strip-slide='1']").click();
  await placeIs(page, "Slide 1 of 3");
});

test("the audience's window follows the presenter, and B blacks it", async () => {
  const { page } = await rig.open(shots ? 2 : 1);
  const audience = await openAudience(page);
  const same = async () => (await momentOf(audience, "audience")) === (await momentOf(page, "current"));
  await until(same, "the audience to show what the presenter shows");
  await press(page, "ArrowRight");
  await press(page, "ArrowRight");
  await until(same, "the audience to follow a click");
  assert.match(await momentOf(audience, "audience"), /:1$/);
  // A slide that comes in with a fade (the last) reaches the audience too.
  await press(page, "End");
  await until(same, "the audience to follow to the last slide");

  await page.keyboard.press("b");
  await page.waitForSelector("[data-black-shown]");
  await until(async () => (await audience.locator("[data-screen=audience]").getAttribute("data-black")) === "true", "black");
  assert.equal(await audience.locator("[data-screen=audience] img").count(), 0);
  if (shots) await audience.screenshot({ path: join(shots, "audience-black.png") });
  await page.keyboard.press("B");
  await audience.waitForSelector("[data-screen=audience][data-black=false] img");
  if (shots) {
    await audience.waitForTimeout(600);
    await audience.screenshot({ path: join(shots, "audience.png") });
  }
});

test("the keys work from the audience's window, which closes with the presenter's", async () => {
  const { page } = await rig.open();
  const audience = await openAudience(page);
  await audience.bringToFront();
  await audience.keyboard.press("ArrowRight");
  await placeIs(page, "Slide 2 of 3 · click 0 of 2");
  await audience.keyboard.press("PageDown");
  await placeIs(page, "Slide 2 of 3 · click 1 of 2");
  // A letter is a command of the talk there too.
  const cover = () => audience.locator("[data-talk-screen=audience]").getAttribute("data-cover");
  await audience.keyboard.press("w");
  await until(async () => (await cover()) === "White", "the white screen");
  await audience.keyboard.press("w");
  await until(async () => (await cover()) === "Nothing", "the slide again");
  // A box over the presenter's view has the keys, as when its own window has the keyboard.
  await audience.keyboard.press("o");
  await page.locator("[data-overview]").waitFor();
  await audience.keyboard.press("Escape");
  await page.locator("[data-overview]").waitFor({ state: "detached" });
  const gone = audience.waitForEvent("close");
  await page.close({ runBeforeUnload: true });
  await gone;
});

test("the timer runs from the start, pauses, and goes back to zero", async () => {
  const { page } = await rig.open();
  const timer = () => page.locator("[data-timer]").innerText();
  // Moved from zero, rather than exactly at one second: on a busy machine a look can
  // come only after the timer has passed it.
  await until(async () => (await timer()) !== "0:00", "the timer to run");
  await page.locator("[data-command=timerToggle]").click();
  const stopped = await timer();
  await page.waitForTimeout(1300);
  assert.equal(await timer(), stopped, "a paused timer does not move");
  await page.locator("[data-command=timerReset]").click();
  await until(async () => (await timer()) === "0:00", "the timer at zero");
  await page.locator("[data-command=timerToggle]").click();
  await until(async () => (await timer()) !== "0:00", "the timer to run again");
});

test("the start screen opens a presentation", async () => {
  const page = await rig.startScreen();
  await page.getByRole("heading", { name: "decker Talk" }).waitFor();
  assert.ok(await page.getByRole("button", { name: "Open…" }).isVisible());
});

test("the presenter's window shows all its buttons on a small screen, and does not scroll", async () => {
  const { page } = await rig.open();
  await page.setViewportSize({ width: 1024, height: 700 });
  await placeIs(page, "Slide 1 of 3");
  const box = await page.locator("[data-command=talkEnd]").boundingBox();
  assert.ok(box.x + box.width <= 1024 && box.y + box.height <= 700, `the End button is at ${JSON.stringify(box)}`);
  const [tall, wide] = await page.evaluate(() => [document.scrollingElement.scrollHeight, document.scrollingElement.scrollWidth]);
  assert.deepEqual([tall, wide], [700, 1024]);
  await page.close();
});

test("Escape closes the times of a rehearsal, and the talk goes on where it was", async () => {
  const { page } = await rig.open();
  await placeIs(page, "Slide 1 of 3");
  await page.locator("[data-command=talkRehearse]").click();
  await press(page, "ArrowRight");
  const place = await placeOf(page);
  await page.locator("[data-command=talkRehearse]").click();
  const times = page.locator("[data-rehearsal]");
  await times.waitFor();
  await page.keyboard.press("Escape");
  await times.waitFor({ state: "detached" });
  assert.equal(await placeOf(page), place);
  // The next talk begins on time.
  await page.keyboard.press("Home");
  await page.locator("[data-command=timerReset]").click();
  await page.locator("[data-pace]").getByText("On time").waitFor();
  // With nothing open, Escape still ends it.
  await page.keyboard.press("Escape");
  await page.locator("[data-place]").waitFor({ state: "detached" });
  await page.close();
});

test("no button of the bar moves when the screen goes black, and the pen's are on one line", async () => {
  const { page } = await rig.open();
  const lefts = () => page.locator("[data-presenter] .bar button").evaluateAll((all) => all.map((one) => Math.round(one.getBoundingClientRect().left)));
  const before = await lefts();
  await page.keyboard.press("b");
  await page.locator("[data-black-shown]").waitFor();
  assert.deepEqual(await lefts(), before);
  await page.keyboard.press("b");
  await page.keyboard.press("p");
  await page.locator("[data-ink-tools] [data-color]").first().waitFor();
  const tops = await page.locator("[data-ink-tools] button").evaluateAll((all) => all.map((one) => {
    const box = one.getBoundingClientRect();
    return Math.round((box.top + box.bottom) / 2);
  }));
  assert.ok(Math.max(...tops) - Math.min(...tops) <= 2, `one line: ${tops}`);
  await page.close();
});

test("another edition is presented, in the audience's window too", async () => {
  const { page } = await rig.open(1, async (_folder, toml) => `${toml}\n[editions.short]\nname = "Short version"\nshows = ["handout"]\n`);
  const audience = await openAudience(page);
  await placeIs(page, "Slide 1 of 3");
  const choose = async (name) => {
    await page.getByRole("button", { name: "Edition…" }).getByText("Edition…").click();
    await page.getByRole("menu", { name: "Edition" }).getByText(name, { exact: true }).click();
  };
  await page.getByRole("button", { name: "Edition…" }).click();
  const list = page.getByRole("menu", { name: "Edition" });
  const names = async () => (await list.getByRole("menuitemcheckbox").allInnerTexts()).map((name) => name.replace(/\s+/g, " ").trim());
  await until(async () => (await names()).length === 4, "the four editions");
  assert.deepEqual((await names()).sort(), ["Every slide", "Handout", "Short version handout", "Talk"]);
  await page.keyboard.press("Escape");
  await choose("Short version");
  await placeIs(page, "Slide 1 of 4");
  const first = await momentOf(page, "current");
  await page.keyboard.press("End");
  await placeIs(page, "Slide 4 of 4");
  const last = await bothLeft(page, audience, first, "the audience at the last slide");
  // The slide of the handout is in it, and has a page in both windows.
  await page.keyboard.press("ArrowLeft");
  await placeIs(page, "Slide 3 of 4");
  await bothLeft(page, audience, last, "the audience at the third");
  await until(() => audience.locator("[data-screen=audience] img").count(), "its picture");
  // Back in the talk, which has not this slide: the first shows.
  await choose("Talk");
  await placeIs(page, "Slide 1 of 3");
  await page.context().close();
});

test("on a small screen with large text, every button of the pen stays in the window", async () => {
  const { page } = await rig.open();
  // 1280 × 720 at 200 %.
  await page.setViewportSize({ width: 640, height: 360 });
  await page.keyboard.press("p");
  const tools = page.locator("[data-ink-tools]");
  await tools.locator("[data-color]").first().waitFor();
  const out = await tools.locator("button").evaluateAll((all) =>
    all.map((one) => one.getBoundingClientRect()).filter((box) => box.left < 0 || box.right > innerWidth || box.top < 0 || box.bottom > innerHeight).length,
  );
  assert.equal(out, 0, `${out} buttons are out of sight`);
  await page.close();
});
