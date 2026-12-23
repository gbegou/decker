// The scenes of decker Talk: what `walk.mjs` takes pictures of.

import { fileURLToPath } from "node:url";
import { readdirSync } from "node:fs";
import { join } from "node:path";
import { answer, RECENT } from "./steps.mjs";
import { talkFolder } from "./samples.mjs";

const pdfs = fileURLToPath(new URL("../talk/e2e/pdf", import.meta.url));

export const talkScenes = {
  async start({ open, step }) {
    const page = await open(null, { "decker.recent": RECENT });
    await step("start", () => page.getByRole("heading", { name: "decker Talk" }).waitFor());
    await step("failed", async () => {
      answer(page, "/nowhere/at/all.dks");
      await page.getByRole("button", { name: /^Open a presentation/ }).click();
      await page.getByRole("alert").waitFor();
    });
  },
  async presenter({ open, step, shot, rig }) {
    const page = await open(await talkFolder(rig.call));
    await page.waitForSelector("[data-screen=current] img");
    await step("first", () => page.waitForSelector("[data-screen=next] img"));
    await step("second", async () => {
      await page.keyboard.press("ArrowRight");
      await page.waitForTimeout(500);
    });
    await step("pen", async () => {
      const box = await page.locator("[data-screen=current]").boundingBox();
      await page.keyboard.press("p");
      await page.mouse.move(box.x + 140, box.y + 200);
      await page.mouse.down();
      await page.mouse.move(box.x + 420, box.y + 210, { steps: 12 });
      await page.mouse.up();
      await page.mouse.move(box.x + 300, box.y + 260, { steps: 3 });
    });
    await page.keyboard.press("Escape");
    await step("black", () => page.keyboard.press("b"));
    await page.keyboard.press("b");
    await step("frozen", async () => {
      await page.locator("[data-command=talkFreeze]").click();
      await page.keyboard.press("ArrowRight");
      await page.keyboard.press("ArrowRight");
      await page.waitForTimeout(500);
    });
    await page.locator("[data-command=talkFreeze]").click();
    await step("overview", async () => {
      await page.keyboard.press("o");
      await page.waitForTimeout(800);
    });
    await page.keyboard.press("Escape");
    await step("help", () => page.keyboard.press("F1"));
    await page.keyboard.press("Escape");
    await step("rehearsal", async () => {
      await page.locator("[data-command=talkRehearse]").click();
      await page.keyboard.press("ArrowRight");
      await page.waitForTimeout(1200);
      await page.keyboard.press("ArrowRight");
      await page.locator("[data-command=talkRehearse]").click();
    });
    await page.locator("[data-rehearsal] button").click();
    await step("last", async () => {
      await page.keyboard.press("End");
      await page.waitForTimeout(500);
    });
    const [audience] = await Promise.all([page.waitForEvent("popup"), page.locator("[data-command=openAudience]").click()]);
    await audience.waitForSelector("[data-screen] img");
    await shot("audience", audience);
    await step("alone", () => page.keyboard.press("v"));
  },
  async pdf({ open, step }) {
    const file = readdirSync(pdfs).find((name) => name.endsWith(".pdf") && !name.includes("power"));
    const page = await open(join(pdfs, file));
    await step("pdf", async () => {
      await page.waitForSelector("[data-screen=current] img");
      await page.waitForTimeout(500);
    });
  },
};
