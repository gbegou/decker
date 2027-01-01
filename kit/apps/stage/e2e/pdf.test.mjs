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

test("the keys of Print open the box, and Enter in its list of editions exports", async () => {
  const { page } = await rig.open();
  await page.keyboard.press("Control+p");
  const box = page.locator("[data-pdf-dialog]");
  await box.locator(".body:not([inert])").waitFor();
  assert.equal(await page.evaluate(() => document.activeElement?.tagName), "SELECT");
  const proposed = new Promise((resolve) => page.once("dialog", (asked) => (resolve(asked.defaultValue()), void asked.dismiss())));
  await page.keyboard.press("Enter");
  assert.match(await proposed, /\.pdf$/);
  await page.close();
});

test("the box remembers the standard and the slides in the presentation", async () => {
  const { page, file } = await rig.open();
  let box = await boxOf(page);
  // A presentation has no list of pages, and prints no authors by itself.
  assert.equal(await box.getByPlaceholder("All, or 1-3, 7").count(), 0);
  assert.equal(await box.getByLabel("Hide authors").count(), 0);
  await box.locator('[data-field="slide-pages"]').selectOption("Clicks");
  await box.getByText("present from a PDF viewer").waitFor();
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

  // The talk was saved: it still is, with the choices in its file.
  await until(async () => /pdf_standard = "a-2b"/.test(await readFile(file, "utf8")), "the standard to be saved");
  assert.match(await readFile(file, "utf8"), /anonymous = true/);
  assert.match(await readFile(file, "utf8"), /pdf_slides = "clicks"/);
  await until(async () => !(await page.getByText("Not saved").isVisible()), "the talk to stay saved");
  box = await boxOf(page);
  assert.equal(await box.locator('[data-field="slide-pages"]').inputValue(), "Clicks");
  assert.equal(await box.getByLabel("PDF standard").inputValue(), "a-2b");
  await page.close();
});

test("the line about the PDF says how many slides were left out, and why", async () => {
  const { page } = await rig.open(1, undefined, (text) => {
    // The second slide is for the talk alone, and the third is a draft.
    let rank = 0;
    return text.replace(/^\[\[slides\]\]\n/gm, (found) => found + (["", 'only = ["talk"]\n', 'only = ["draft"]\n'][rank++] ?? ""));
  });
  const exported = async (edition) => {
    const box = await boxOf(page);
    await box.locator('[data-field="edition"]').selectOption(edition);
    const target = join(await mkdtemp(join(tmpdir(), "decker-pdf-")), "out.pdf");
    page.once("dialog", (dialog) => dialog.accept(target));
    await box.getByRole("button", { name: "Export…" }).click();
    await page.getByText("Exported to").waitFor();
    const said = await page.getByRole("list", { name: "Parts not exported" }).locator("li").allInnerTexts();
    await page.keyboard.press("Escape");
    return said;
  };
  assert.deepEqual(await exported("handout"), ["One slide was left out: it isn't in the handout.", "One draft slide was left out."]);
  assert.deepEqual(await exported("talk"), ["One draft slide was left out."]);
  await page.close();
});

test("a handout on paper has several slides on a page, and lines", async () => {
  const { page, file } = await rig.open();
  let box = await boxOf(page);
  await box.locator('[data-field="slide-pages"]').selectOption("Sheets");
  await box.locator('[data-field="per-page"]').selectOption("2");
  await box.getByLabel("Lines for notes").check();
  const target = join(await mkdtemp(join(tmpdir(), "decker-pdf-")), "paper.pdf");
  page.once("dialog", (dialog) => dialog.accept(target));
  await box.getByRole("button", { name: "Export…" }).click();
  await page.getByText("Exported to").waitFor();
  // A4, upright.
  assert.match(await readFile(target, "latin1"), /MediaBox\s*\[0 0 595\.\d+ 841\.\d+\]/);
  await until(async () => /pdf_slides = "sheets-2-lines"/.test(await readFile(file, "utf8")), "the choice to be saved");
  box = await boxOf(page);
  assert.equal(await box.locator('[data-field="per-page"]').inputValue(), "2");
  assert.ok(await box.getByLabel("Lines for notes").isChecked());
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

test("a talk with unsaved work is not saved by an export", async () => {
  const { page, file } = await rig.open();
  const before = await readFile(file, "utf8");
  await page.getByRole("button", { name: "Add slide" }).click();
  await page.getByText("Not saved").waitFor();
  const box = await boxOf(page);
  await box.locator('[data-field="slide-pages"]').selectOption("Clicks");
  const target = join(await mkdtemp(join(tmpdir(), "decker-pdf-")), "talk.pdf");
  page.once("dialog", (dialog) => dialog.accept(target));
  await box.getByRole("button", { name: "Export…" }).click();
  await page.getByText("Exported to").waitFor();
  assert.ok(await page.getByText("Not saved").isVisible());
  assert.equal(await readFile(file, "utf8"), before);
  await page.close();
});
