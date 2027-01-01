// decker Write from end to end: what can be read whole. With the words of the interface as long as German
// ones, and with long names and addresses, nothing in the panels and the bars is cut.

import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { badOf, lengthened, wordsOf } from "../../looks/measure.mjs";
import { load } from "../../words/load.mjs";
import { start } from "./harness.mjs";
import { menu, unfold } from "./steps.mjs";

const [{ en }] = await load("en.ts");
const words = wordsOf(en);

const PAPER = `+++
title = "Resonant amplification of internal tides over a stratified ridge"
affiliations = ["Department of Physics and Technology, University of Bergen"]
keywords = ["internal waves", "stratified flows", "topographic effects"]

[[authors]]
name = "Ana Lopes"
email = "ana.lopes.de.almeida@example.org"
affiliations = [0]
+++

# Results

The ridge is in @fig:none.

| a | b |
|---|---|
| 1 | 2 |
`;

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** What is cut in the window as it is, and with longer words. */
async function cut(page) {
  const wrong = async () => (await badOf(page)).filter((one) => /^(cut|out of its button|field too narrow)/.test(one));
  return [...(await wrong()), ...(await lengthened(page, words, wrong))];
}

test("nothing is cut in the panels and the bars of the smallest window, even with long words", async () => {
  const { page } = await rig.open(PAPER);
  await page.setViewportSize({ width: 1024, height: 640 });
  await menu(page, "View", "toggleDocument");
  await page.getByLabel("Author email").waitFor();
  await unfold(page);
  assert.deepEqual(await cut(page), [], "the panel of the document");
  await page.locator("[data-pane=whole] [data-close-panel]").click();

  await page.keyboard.press("Control+f");
  await page.getByRole("search").getByRole("textbox").first().fill("ridge");
  await page.getByRole("button", { name: "Replace in title block" }).waitFor();
  assert.deepEqual(await cut(page), [], "the find bar");
  const lines = await page.getByRole("search").getByRole("button").evaluateAll((all) => all.filter((one) => one.offsetHeight > 30).map((one) => one.innerText));
  assert.deepEqual(lines, [], "each button of the find bar is on one line");
  await page.keyboard.press("Escape");
  await page.close();
});

test("the panel of a table holds its buttons, and the list of styles says it is a table", async () => {
  const { page } = await rig.open(PAPER);
  await page.setViewportSize({ width: 1024, height: 640 });
  await page.locator(".sheet img").first().click({ position: { x: 200, y: 200 } });
  await page.keyboard.press("Control+End");
  const styles = page.getByRole("combobox", { name: "Paragraph style" });
  await page.waitForFunction(() => document.querySelector("select[aria-label='Paragraph style']")?.selectedOptions[0]?.text === "Table");
  assert.ok(await styles.isDisabled());
  await menu(page, "View", "toggleInspector");
  await page.locator("[data-table=rowAbove]").waitFor();
  assert.deepEqual(await cut(page), []);
  await page.close();
});
