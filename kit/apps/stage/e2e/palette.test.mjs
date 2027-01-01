// The command palette of decker Stage, opened on a slow machine: the keys pressed right after its
// shortcut are for it, and the command chosen acts on what is selected by then. It goes to a slide too.

import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { slowly } from "../../ui/e2e/fields.mjs";
import { start, until } from "./harness.mjs";

let rig;
before(async () => (rig = await start()));
after(() => rig?.stop());

for (const first of [[], ["Tab"]]) {
  test(`${[...first, "Enter"].join(" and ")} pressed right after the palette's shortcut and a name are not lost`, async () => {
    const { page } = await rig.open(1, slowly);
    await page.locator("svg.overlay").first().waitFor();
    const slides = page.locator("[data-slide-item]");
    const before = await slides.count();
    // The window has not heard yet of what is selected as the presentation opens.
    for (const key of ["Control+Shift+P", ...first]) await page.keyboard.press(key);
    await page.keyboard.type("duplicate slide");
    await page.keyboard.press("Enter");
    await until(async () => (await slides.count()) === before + 1, "the copy of the slide");
    assert.equal(await page.getByRole("dialog").count(), 0, "the palette is closed");
    await page.close();
  });
}

test("the palette goes to a slide, and says which one the edition seen leaves out", async () => {
  // Slowly: the palette is open before the numbers of the slides are known, and follows them.
  const { page } = await rig.open(1, slowly);
  const third = page.locator("[data-slide-item]").nth(2);
  await third.click({ button: "right" });
  await page.locator("[data-slide-menu] [data-command=onlyInHandout]").click();
  await third.locator("[data-only-mark=handout]").waitFor();
  await page.locator("[data-slide-item]").first().click();
  await page.keyboard.press("Control+Shift+P");
  const box = page.getByRole("dialog");
  await box.getByRole("option").first().waitFor();
  assert.equal(await box.getByRole("option", { name: /^Slide 2.1/ }).count(), 0, "no slide before something is typed");
  await page.keyboard.type("2.1");
  await box.getByRole("option", { name: /^Slide 2\.1/ }).waitFor();
  await page.keyboard.press("Enter");
  await until(async () => (await third.getAttribute("aria-current")) === "true", "the third slide to be shown");
  // Seen as the talk, the slide is there, and said to be out of it.
  await page.getByRole("menuitem", { name: "View", exact: true }).click();
  await page.locator("[data-menu-command=viewEdition]").click();
  await page.getByRole("menu", { name: "Edition" }).getByText("Talk", { exact: true }).click();
  await page.keyboard.press("Control+Shift+P");
  await page.keyboard.type("2.1");
  await box.getByRole("option", { name: /not in Talk/ }).waitFor();
  await page.keyboard.press("Escape");
  await page.close();
});
