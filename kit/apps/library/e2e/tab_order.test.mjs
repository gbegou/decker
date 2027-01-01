// Tab in the forms of decker Library: the fields first, in the order they are filled in, and what
// removes something after them.

import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { between, tabbed } from "../../ui/e2e/tab_order.mjs";
import { start } from "./harness.mjs";
import { LIBRARY } from "./samples.mjs";

let rig;
before(async () => (rig = await start()));
after(() => rig?.stop());

test("no button that removes something sits between the fields of an entry, of its files or of the options", async () => {
  const { page } = await rig.open(LIBRARY.replace("doi      = {10.5555/tides.1},", "doi      = {10.5555/tides.1},\n  file     = {One:papers/one.pdf:PDF;Two:papers/two.pdf:PDF},"));
  const row = page.locator(".entries [role=option]").filter({ hasText: "Tidal bores" }).first();
  await row.click();
  const wrong = [];
  const files = page.getByRole("article", { name: "roe2001", exact: true }).getByRole("region", { name: "Files" });
  await files.getByRole("button", { name: "Remove" }).nth(1).waitFor();
  // The files have a field while one is described.
  await files.getByRole("button", { name: "Describe" }).first().click();
  wrong.push(...between(await tabbed(page, files)).map((found) => `files: ${found}`));

  await row.focus();
  await page.keyboard.press("Enter");
  const form = page.getByRole("form", { name: "Edit" });
  await form.waitFor();
  const fields = await tabbed(page, form);
  assert.ok(fields.filter((one) => one.kind === "field").length > 3, "the entry has fields");
  wrong.push(...between(fields).map((found) => `entry: ${found}`));
  await form.getByRole("button", { name: "Cancel" }).click();

  // The keys that open the settings of the other apps.
  await page.keyboard.press("Control+,");
  const box = page.getByRole("dialog", { name: "Settings" });
  await box.waitFor();
  wrong.push(...between(await tabbed(page, box)).map((found) => `options: ${found}`));
  assert.deepEqual(wrong, []);
  await page.close();
});
