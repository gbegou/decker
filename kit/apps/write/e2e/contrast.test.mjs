// decker Write from end to end: what can be read. In both themes, on a large screen, nothing the
// window shows has less contrast than WCAG AA asks for, and in the smallest window every panel of
// the right side keeps room for what it holds.

import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { weakOf } from "../../looks/contrast.mjs";
import { start } from "./harness.mjs";
import { menu, TEXT, unfold } from "./steps.mjs";

const NOTATIONS = "languages = ['en', 'fr']\n\n[notations.speed]\nsymbol = { en = 'u', fr = 'v' }\n";

/** The panels of the right side, each with the menu it is opened from. */
const PANELS = [["View", "toggleInspector"], ["View", "toggleDocument"], ["View", "toggleReview"], ["Macros", "toggleMacros"], ["View", "toggleProblems"], ["File", "toggleVersions"]];

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

for (const colorScheme of ["light", "dark"]) {
  test(`every word and every button can be read in the ${colorScheme} theme`, async () => {
    const { page } = await rig.open(TEXT, { "notations.toml": NOTATIONS });
    await page.emulateMedia({ colorScheme });
    await page.setViewportSize({ width: 1920, height: 1080 });
    for (const [name, command] of PANELS) await menu(page, name, command);
    await unfold(page);
    assert.deepEqual(await weakOf(page), []);
    await menu(page, "View", "toggleNotations");
    await page.getByRole("article", { name: "speed" }).getByRole("button", { name: "Edit" }).click();
    await page.getByLabel("Meaning (fr)").scrollIntoViewIfNeeded();
    assert.deepEqual(await weakOf(page), []);
    await page.close();
  });
}

test("a text too pale for its background is found", async () => {
  const { page } = await rig.open(TEXT);
  await page.addStyleTag({ content: "[data-status=words] { opacity: 0.4 }" });
  assert.match((await weakOf(page)).join(), /words/);
  await page.close();
});

test("six panels in the smallest window each keep some lines, and the last one opened is in sight", async () => {
  const { page } = await rig.open(TEXT);
  await page.setViewportSize({ width: 800, height: 500 });
  for (const [name, command] of PANELS) await menu(page, name, command);
  const panels = await page.locator("[data-pane].side-panel").evaluateAll((all) =>
    all.map((one) => ({ pane: one.dataset.pane, height: one.offsetHeight, top: one.getBoundingClientRect().top, foot: one.getBoundingClientRect().bottom })),
  );
  assert.equal(panels.length, 6);
  assert.deepEqual(panels.filter((one) => one.height < 120), []);
  const versions = panels.find((one) => one.pane === "versions");
  assert.ok(versions.top > 80 && versions.foot <= 480, JSON.stringify(versions));
  await page.close();
});
