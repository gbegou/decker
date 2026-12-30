// decker Write from end to end: the formats of characters and what the Insert menu adds.

import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { slowly } from "../../ui/e2e/fields.mjs";
import { start, until } from "./harness.mjs";
import { atEndOfSecondParagraph, menu, savedMatching, selectLastWord, TEXT } from "./steps.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

test("a word is raised, highlighted, set in small capitals and given a style of its own", async () => {
  const { page, file } = await rig.open(TEXT);
  await selectLastWord(page);
  await menu(page, "Format", "superscript");
  await savedMatching(page, file, /The second \^paragraph\^\./);
  // The button takes it back; the selection stayed.
  await page.locator("[data-command=superscript]").click();
  await page.keyboard.press("Control+Shift+h");
  await savedMatching(page, file, /\[paragraph\]\{highlight="#ffff00"\}/);
  await page.keyboard.press("Control+Shift+h");
  await page.keyboard.press("Control+Shift+k");
  await savedMatching(page, file, /\[paragraph\]\{\.smallcaps\}/);
  await page.keyboard.press("Control+Shift+k");
  await menu(page, "Format", "charStyle");
  await page.getByRole("textbox", { name: "Character style" }).fill("Species");
  await page.keyboard.press("Enter");
  await savedMatching(page, file, /\[paragraph\]\{style="Species"\}/);
  await menu(page, "Format", "clearCharStyle");
  await menu(page, "Format", "textColor");
  await page.getByRole("group", { name: "Text color" }).locator("input[type=color]").fill("#00aa00");
  await page.getByRole("button", { name: "Apply" }).click();
  await savedMatching(page, file, /\[paragraph\]\{color="#00aa00"\}/);
  await page.close();
});

test("a link is made with Mod+K, opened, changed from inside it, and removed", async () => {
  const { page, file } = await rig.open(TEXT);
  await selectLastWord(page);
  // The address typed is completed.
  await page.keyboard.press("Control+k");
  await page.getByRole("textbox", { name: "Link address" }).fill("example.org");
  await page.keyboard.press("Enter");
  await savedMatching(page, file, /\[paragraph\]\(https:\/\/example\.org\)/);
  // With a bare caret inside the link, the bar shows its address and opens it.
  // The caret was in the link already: it is seen to leave it before it comes back.
  const button = page.locator("[data-command=link]");
  await page.keyboard.press("End");
  await until(async () => (await button.getAttribute("aria-pressed")) !== "true", "the caret after the link");
  await page.keyboard.press("ArrowLeft");
  await page.keyboard.press("ArrowLeft");
  await until(async () => (await button.getAttribute("aria-pressed")) === "true", "the caret in the link");
  await page.keyboard.press("Control+k");
  const field = page.getByRole("textbox", { name: "Link address" });
  assert.equal(await field.inputValue(), "https://example.org");
  // The page notes the address instead of opening it (see the harness): no tab, no network.
  await page.getByRole("button", { name: "Open", exact: true }).click();
  const opened = () => page.evaluate(() => globalThis.deckerAddresses ?? []);
  await until(async () => (await opened()).length === 1, "the address to be opened");
  assert.deepEqual(await opened(), ["https://example.org"]);
  // Changed from the caret: the whole link takes the new address; then it goes.
  await field.fill("typst.app");
  await page.keyboard.press("Enter");
  await savedMatching(page, file, /The second \[paragraph\]\(https:\/\/typst\.app\)\./);
  await menu(page, "Format", "removeLink");
  await savedMatching(page, file, /The second paragraph\./);
  await page.close();
});

test("the Insert menu adds a page break, lists, raw Typst and an index entry, and a key makes a heading", async () => {
  const { page, file } = await rig.open(TEXT);
  const panel = page.getByRole("region", { name: "Properties" });
  // An index entry after the selected word, written in its panel.
  await selectLastWord(page);
  await page.keyboard.press("Control+Alt+x");
  const entry = panel.getByLabel("Entry", { exact: true });
  await until(async () => (await entry.inputValue()) === "paragraph", "the entry of the selected word");
  await entry.fill("tide!spring");
  await entry.press("Enter");
  await savedMatching(page, file, /The second paragraph\[\]\{\.index entry="tide!spring"\}\./);

  await atEndOfSecondParagraph(page);
  await page.keyboard.press("Control+Enter");
  await menu(page, "Insert", "insertContents");
  await menu(page, "Insert", "insertIndex");
  await menu(page, "Insert", "insertRaw");
  const typst = panel.getByLabel("Typst markup");
  await typst.fill("#text(red)[Hot]");
  await typst.press("Tab");
  const text = await savedMatching(page, file, /```\{=typst\}\n#text\(red\)\[Hot\]\n```/);
  assert.match(text, /\\newpage/);
  assert.match(text, /::: \{\.contents\}/);
  assert.match(text, /::: \{\.index\}/);
  // The contents list the sections on the page.
  await until(async () => (await page.locator(".sheet").count()) === 2, "the page after the break");

  // Control, Alt and 2 make the first paragraph a subsection.
  await page.getByRole("button", { name: "Introduction", exact: true }).click();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Control+Alt+2");
  await savedMatching(page, file, /## The first paragraph\./);
  await page.close();
});

test("bold, italic and the rest pressed at a caret are for the letters typed next, until they are pressed again", async () => {
  // All that the session says is late: the keys do not wait for the button to show.
  const { page, file } = await rig.open(TEXT, {}, { prepare: slowly });
  await atEndOfSecondParagraph(page);
  await page.keyboard.type(" It is ");
  await page.keyboard.press("Control+b");
  await page.keyboard.type("de");
  await page.keyboard.press("Control+i");
  await page.keyboard.type("ep");
  await page.keyboard.press("Control+i");
  await page.keyboard.press("Control+b");
  await page.keyboard.type(" and ");
  for (const [key, word] of [["Control+u", "low"], ["Control+Shift+k", "caps"], ["Control+=", "sub"]]) {
    await page.keyboard.press(key);
    await page.keyboard.type(word);
    await page.keyboard.press(key);
    await page.keyboard.type(" ");
  }
  await page.keyboard.type("end.");
  await savedMatching(page, file, /paragraph\.\sIt is \*\*de\*ep\*\*\* and \[low\]\{\.underline\} \[caps\]\{\.smallcaps\} ~sub~ end\./);
  await page.close();
});

test("the button of a style pressed at a caret shows it on, and moving the caret forgets it", async () => {
  const { page, file } = await rig.open(TEXT);
  await atEndOfSecondParagraph(page);
  const bold = page.locator("[data-command=bold]");
  const on = async () => (await bold.getAttribute("aria-pressed")) === "true";
  await bold.click();
  await until(on, "bold to be on");
  await page.keyboard.press("ArrowLeft");
  await until(async () => !(await on()), "bold to be off");
  await page.keyboard.press("ArrowRight");
  await page.keyboard.type(" Plain");
  await bold.click();
  await until(on, "bold to be on again");
  await page.keyboard.type(" strong");
  assert.equal(await on(), true, "still on after the letters");
  // An accent composed by the keyboard has the style too.
  const session = await page.context().newCDPSession(page);
  await session.send("Input.imeSetComposition", { text: "´", selectionStart: 1, selectionEnd: 1 });
  await session.send("Input.insertText", { text: "é" });
  await savedMatching(page, file, /paragraph\.\sPlain\s*\*\* ?strongé\*\*/);
  await page.close();
});
