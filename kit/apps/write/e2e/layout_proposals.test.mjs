// A change proposed for the layout of a document: its card in the review panel, with the options it
// changes and a page as it would be.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";

let rig;
before(async () => (rig = await start()));
after(async () => rig?.stop());

const proposal = (id, label, path, before, to) => `[[proposals]]
id = ${id}
label = "${label}"
author = "Helper"
date = "2026-12-25T10:00:00Z"

[[proposals.changes]]
path = ${path}
${before}to = ${to}
`;
const TEXT = `+++
title = "Tides"

${proposal(1, "Two columns, as the journal asks", '["page", "columns"]', "", 2)}
${proposal(2, "Larger text", '["text", "size"]', 'before = "9pt"\n', '"14pt"')}+++

# Method

${"The tide rises twice a day in the bay. ".repeat(40)}
`;

test("a layout that is proposed shows its options and a page, and is made or refused", async () => {
  const { page, file } = await rig.open(TEXT);
  // The panel opens by itself: nothing on the pages says that something waits.
  const cards = page.locator("[data-layout-proposal]");
  await until(async () => (await cards.count()) === 2, "the two cards");
  const columns = page.locator("[data-layout-proposal='1']");
  await columns.locator("img").waitFor();
  assert.match(await columns.innerText(), /Two columns, as the journal asks/);
  assert.match(await columns.locator("[data-proposed-fields]").innerText(), /Columns: 1 → 2/);
  // The size was changed since: that one can only be refused.
  const size = page.locator("[data-layout-proposal='2']");
  assert.match(await size.innerText(), /only reject this proposal/);
  assert.ok(await size.locator("[data-decide=Accept]").isDisabled());
  if (process.env.DECKER_PICTURES) await page.screenshot({ path: join(process.env.DECKER_PICTURES, "layout-proposal.png") });

  await size.locator("[data-decide=Reject]").click();
  await until(async () => (await cards.count()) === 1, "one to be left");
  await columns.locator("[data-decide=Accept]").focus();
  await page.keyboard.press("Enter");
  await until(async () => (await cards.count()) === 0, "nothing to wait");
  await until(() => page.evaluate(() => document.activeElement.closest("[data-pane=text]") !== null), "the pages to have the keyboard when the list is empty");
  await page.keyboard.press("Control+s");
  const saved = await until(async () => {
    const text = await readFile(file, "utf8");
    return /columns = 2/.test(text) && text;
  }, "the layout to be saved");
  assert.doesNotMatch(saved, /proposals/);
  // Both can be taken back.
  await page.keyboard.press("Control+z");
  await until(async () => (await cards.count()) === 1, "the proposal to be back");
  await page.close();
});
