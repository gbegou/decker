// The scenes of decker Stage: what `walk.mjs` takes pictures of.

import { answer, choose, everyMenu, RECENT } from "./steps.mjs";
import { talkFolder } from "./samples.mjs";

/** Opens the talk and waits for its first slide. */
async function talk({ rig, open }) {
  const page = await open(await talkFolder(rig.call), { "decker.author": "Ana Lopes" });
  await page.waitForSelector(".sheet img");
  await page.waitForTimeout(800);
  return page;
}

/** Shows the slide of a rank, from 0. */
const slide = async (page, rank) => {
  await page.locator("[data-slide-item]").nth(rank).click();
  await page.waitForTimeout(500);
};

/** Chooses an element of the slide by its rank among those of the canvas. */
async function choosing(page, rank) {
  const box = await page.locator("rect.frame[data-element]").nth(rank).boundingBox();
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
  await page.locator("[data-element-panel]").waitFor();
}

export const stageScenes = {
  async start({ open, step }) {
    const page = await open(null, { "decker.recent": RECENT, "decker.author": "Ana Lopes" });
    await step("start", () => page.getByRole("heading", { name: "decker Stage" }).waitFor());
  },
  async slides(tools) {
    const page = await talk(tools);
    const count = await page.locator("[data-slide-item]").count();
    for (let rank = 0; rank < count; rank += 1) await tools.step(`slide-${rank + 1}`, () => slide(page, rank));
  },
  async menus(tools) {
    const page = await talk(tools);
    await everyMenu(page, tools.step);
  },
  async elements(tools) {
    const { step } = tools;
    const page = await talk(tools);
    await slide(page, 3);
    await step("text", () => choosing(page, 1));
    await step("text-low", () => page.locator("aside.right .side-panel").first().evaluate((box) => { for (const one of [box, ...box.querySelectorAll("*")]) one.scrollTop = 99999; }));
    await step("typing", async () => {
      const box = await page.locator("rect.frame[data-element]").nth(1).boundingBox();
      await page.mouse.dblclick(box.x + 60, box.y + 20);
      await page.waitForTimeout(400);
    });
    await page.keyboard.press("Escape");
    await step("picture", () => choosing(page, 2));
    await slide(page, 4);
    await step("table", () => choosing(page, 3));
    await step("dragging", async () => {
      const box = await page.locator("rect.frame[data-element]").nth(2).boundingBox();
      await page.mouse.move(box.x + 50, box.y + 50);
      await page.mouse.down();
      await page.mouse.move(box.x + 20, box.y + 60, { steps: 5 });
      await page.mouse.move(box.x + 46, box.y + 49, { steps: 5 });
    });
    await page.mouse.up();
    await step("shape", async () => {
      await page.keyboard.press("Escape");
      await choose(page, "Insert", "insertRectangle");
      await page.locator("[data-element-panel]").waitFor();
    });
    await step("context", async () => {
      const box = await page.locator("rect.frame.chosen").first().boundingBox();
      await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2, { button: "right" });
    });
    await page.keyboard.press("Escape");
    await step("slide-menu", () => page.locator("[data-slide-item]").nth(2).click({ button: "right" }));
    await page.keyboard.press("Escape");
  },
  async builds(tools) {
    const { step } = tools;
    const page = await talk(tools);
    await slide(page, 5);
    await step("slide", () => page.waitForTimeout(100));
    await step("element", () => choosing(page, 1));
    await step("timeline", () => page.locator("[data-timeline]").scrollIntoViewIfNeeded());
    await step("click-view", () => page.locator("[data-view-click='0']").click());
  },
  async design(tools) {
    const { step } = tools;
    const page = await talk(tools);
    await step("layouts", () => choose(page, "Slide", "editLayouts"));
    await step("theme", () => page.locator("[data-design-item^='Theme:']").first().click());
  },
  async panels(tools) {
    const { step } = tools;
    const page = await talk(tools);
    await step("review", () => choose(page, "View", "toggleReview"));
    await step("source", () => choose(page, "View", "toggleSlideSource"));
    await choose(page, "View", "toggleSlideSource");
    await step("macros", () => choose(page, "Macros", "toggleMacros"));
    await step("problems", () => choose(page, "View", "toggleProblems"));
  },
  async picker(tools) {
    const { step, rig } = tools;
    const page = await talk(tools);
    const other = await talkFolder(rig.call);
    await step("picker", async () => {
      answer(page, other);
      await choose(page, "Slide", "slidesFrom");
      await page.locator("[data-pick] img").nth(3).waitFor();
      await page.locator('[data-pick="1"]').click();
    });
  },
  async notices(tools) {
    const { step } = tools;
    const page = await talk(tools);
    await step("palette", async () => {
      await page.keyboard.press("Control+Shift+p");
      await page.keyboard.type("slide");
    });
    await page.keyboard.press("Escape");
    await step("help", () => page.keyboard.press("F1"));
    await page.keyboard.press("Escape");
    await step("pdf", () => choose(page, "File", "exportPdf"));
    await step("exported", async () => {
      answer(page, "/tmp/decker-looks-talk.pdf");
      await page.locator("[data-pdf-dialog] .main").click();
      await page.getByText("Exported to").waitFor({ timeout: 40000 });
    });
    await step("presenting", () => choose(page, "File", "present"));
  },
};
