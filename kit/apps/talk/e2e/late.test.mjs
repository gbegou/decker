// The audience's window of decker Talk when the host answers late: a busy computer, or slides with
// large photos. Whatever the delay, it must come to the slide the presenter shows, as it is now.

import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { heldWindows, start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** The moment a screen shows, as "slide:click". */
const momentOf = (page, name) => page.locator(`[data-screen=${name}]`).getAttribute("data-moment");

/** A promise settled after some milliseconds. */
const later = (wait) => new Promise((resolve) => setTimeout(resolve, wait));

/** Opens the presenter's window and the audience's. Gives both pages, and what the host answers each (`heldWindows`). */
async function openBoth(change = undefined) {
  let windows;
  const { page } = await rig.open(1, change, async (fresh) => {
    windows = await heldWindows(fresh.context());
  });
  const [audience] = await Promise.all([page.waitForEvent("popup"), page.locator("[data-command=openAudience]").click()]);
  await audience.waitForSelector("[data-screen=audience] img");
  return { page, audience, presenterHost: windows[0], audienceHost: windows[1] };
}

test("the audience follows while the speaker moves the laser, however late the pictures", async () => {
  const { page, audience, audienceHost } = await openBoth();
  let asked = 0;
  audienceHost.hold = (call) => {
    if (call.type !== "SlidesPresent") return undefined;
    asked += 1;
    return later(1000);
  };
  await page.keyboard.press("l");
  const box = await page.locator("[data-screen=current] [data-slide]").boundingBox();
  // The mouse goes round on the slide without a rest, as a hand that points does.
  let moving = true;
  const hand = (async () => {
    for (let turn = 0; moving; turn += 0.2) {
      await page.mouse.move(box.x + box.width * (0.5 + 0.2 * Math.cos(turn)), box.y + box.height * (0.5 + 0.2 * Math.sin(turn)));
      await later(30);
    }
  })();
  try {
    await audience.waitForSelector("[data-pointer]");
    const first = await momentOf(audience, "audience");
    await page.keyboard.press("End");
    await until(async () => (await momentOf(audience, "audience")) !== first, "the audience at the last slide", 10000);
    assert.equal(asked, 1, "a move of the laser asks no picture");
  } finally {
    moving = false;
    await hand;
  }
  assert.equal(await momentOf(audience, "audience"), await momentOf(page, "current"));
  await page.context().close();
});

test("a picture that comes after a newer one does not take its place", async () => {
  const { page, audience, audienceHost } = await openBoth(async (_folder, toml) => `${toml}\n[editions.short]\nname = "Short version"\nshows = ["handout"]\n`);
  // Each picture says which question it answers.
  audienceHost.change = (call, reply, rank) => {
    if (call.type === "SlidesPresent" && reply.value) reply.value.page.svg = reply.value.page.svg.replace("</svg>", `<!--answer ${rank}--></svg>`);
    return reply;
  };
  /** The questions asked from here on, by rank; the first waits for its answer until `free` is called. */
  const asked = [];
  let free;
  audienceHost.hold = (call, rank) => {
    if (call.type !== "SlidesPresent") return undefined;
    asked.push(rank);
    return asked.length === 1 ? new Promise((resolve) => (free = resolve)) : undefined;
  };
  const choose = async (name) => {
    await page.getByRole("button", { name: "Edition…" }).getByText("Edition…").click();
    await page.getByRole("menu", { name: "Edition" }).getByText(name, { exact: true }).click();
  };
  /** The question what the audience sees answers; `NaN` while one picture takes the place of another, whose address is given back. */
  const answerShown = async () => {
    const svg = await audience
      .locator("[data-screen=audience] img")
      .last()
      .evaluate((image) => fetch(image.src).then((found) => found.text(), () => ""));
    return Number(/<!--answer (\d+)-->/.exec(svg)?.[1]);
  };
  // The same slide is asked again at each change of edition: it may have another number.
  await choose("Short version");
  await until(() => asked.length === 1, "the slide asked again");
  await choose("Talk");
  await until(() => asked.length === 2, "the slide asked once more");
  await until(async () => (await answerShown()) === asked[1], "the last answer");
  free();
  await later(500);
  assert.equal(await answerShown(), asked[1], "the last answer stays");
  await page.context().close();
});
