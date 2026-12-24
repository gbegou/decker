// The box "Export as PDF" of decker Stage: which slides, the standard kept in the
// presentation, an anonymous file, and the way to the slide a problem is on.

import assert from "node:assert/strict";
import { mkdtemp, readFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** Opens the box, and waits until it knows the presentation. */
async function boxOf(page) {
  await page.keyboard.press("Control+Shift+E");
  const box = page.locator("[data-pdf-dialog]");
  await box.locator(".body:not([inert])").waitFor();
  return box;
}

test("the box remembers the standard and the slides in the presentation", async () => {
  const { page, file } = await rig.open();
  let box = await boxOf(page);
  // A presentation has no list of pages, and prints no authors by itself.
  assert.equal(await box.getByLabel("Pages").count(), 0);
  assert.equal(await box.getByLabel("Hide authors").count(), 0);
  await box.getByLabel("Slides").selectOption("Talk");
  await box.getByText("one page per click").waitFor();
  await box.getByLabel("PDF standard").selectOption("a-2b");
  await box.getByLabel("Anonymous file").check();
  await until(async () => (await box.getByLabel("Title", { exact: true }).inputValue()) === "", "no title");
  assert.ok(await box.getByLabel("Title", { exact: true }).isDisabled());

  const target = join(await mkdtemp(join(tmpdir(), "decker-pdf-")), "out.pdf");
  let proposed = "";
  page.once("dialog", (dialog) => ((proposed = dialog.defaultValue()), dialog.accept(target)));
  await box.getByRole("button", { name: "Export…" }).click();
  await page.getByText("Exported to").waitFor();
  assert.match(proposed, /-talk\.pdf$/);
  const pdf = await readFile(target, "latin1");
  assert.match(pdf, /pdfaid:part/);
  assert.doesNotMatch(pdf, /<dc:(title|creator|subject)/);

  await page.keyboard.press("Control+s");
  await until(async () => /pdf_standard = "a-2b"/.test(await readFile(file, "utf8")), "the standard to be saved");
  assert.match(await readFile(file, "utf8"), /anonymous = true/);
  assert.match(await readFile(file, "utf8"), /pdf_slides = "talk"/);
  box = await boxOf(page);
  assert.equal(await box.getByLabel("Slides").inputValue(), "Talk");
  assert.equal(await box.getByLabel("PDF standard").inputValue(), "a-2b");
  await page.close();
});

test("a problem of the standard leads to its slide", async () => {
  const { page } = await rig.open(1, undefined, (text) => text.replace(/^alt = .*\n/m, ""));
  const box = await boxOf(page);
  await box.getByLabel("PDF standard").selectOption("ua-1");
  await box.locator(".problems").getByRole("button").first().click();
  await box.waitFor({ state: "detached" });
  await page.locator("[data-element-panel]").waitFor();
  await page.close();
});
