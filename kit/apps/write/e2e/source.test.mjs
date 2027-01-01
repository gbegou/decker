// decker Write from end to end: the Source panel. What decker keeps can be edited, what the Typst
// and LaTeX exports write can be read and copied, and all follow the cursor of the pages.

import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { lateMessages } from "../../ui/e2e/page.mjs";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** Long enough that its end is not in view when its start is. */
const LONG = `# Start\n\n${Array.from({ length: 60 }, (_, at) => `Paragraph ${at} of *many*.`).join("\n\n")}\n\n$$ E = m c^2 $$ {#eq:energy}\n\n# End\n\nSee @eq:energy.\n`;

const pane = (page) => page.locator("[data-pane=source]");
/** The text that is marked in the panel. */
const marked = async (page) => (await pane(page).locator(".cm-followed").allInnerTexts()).join("\n");
const isMarked = (page, text) => until(async () => (await marked(page)) === text, `"${text}" to be marked`);

/** Whether what is marked can be seen in the panel. */
const seen = (page) =>
  pane(page).evaluate((panel) => {
    const [mark, box] = [panel.querySelector(".cm-followed")?.getBoundingClientRect(), panel.querySelector(".cm-scroller").getBoundingClientRect()];
    return Boolean(mark) && mark.top >= box.top && mark.bottom <= box.bottom;
  });

async function opened(rig, prepare) {
  const { page } = await rig.open(LONG, {}, { prepare });
  await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  await page.getByRole("button", { name: "End", exact: true }).click();
  await page.keyboard.press("Control+Alt+s");
  await pane(page).waitFor();
  return page;
}

test("the panel opens at the cursor, and follows it", async () => {
  const page = await opened(rig);
  await isMarked(page, "# End");
  await until(() => seen(page), "the heading to be in view");
  await page.getByRole("button", { name: "Start", exact: true }).click();
  await isMarked(page, "# Start");
  await until(() => seen(page), "the start to be in view");
  // What is typed on the page is there too.
  await page.keyboard.press("End");
  await page.keyboard.type("ing");
  await isMarked(page, "# Starting");
  await page.close();
});

test("the Typst of the export is read, copied, and leads back to the page", async () => {
  const page = await opened(rig);
  await pane(page).getByRole("button", { name: "Typst", exact: true }).click();
  await isMarked(page, "= End");
  await until(() => seen(page), "the heading to be in view");
  await pane(page).getByText("Read-only: decker writes this text from the document.").waitFor();
  await pane(page).getByRole("button", { name: "Copy", exact: true }).click();
  await page.getByText("Source copied").waitFor();
  const copied = await page.evaluate(() => navigator.clipboard.readText());
  assert.match(copied, /^#import "decker.typ"/);
  assert.match(copied, /<eq:energy>[^]*= End\n\nSee @eq:energy\.\n$/);

  // A click goes to what it is on: the caret in a text, the whole of an equation.
  await pane(page).locator(".cm-line", { hasText: "See @eq:energy." }).click();
  await isMarked(page, "See @eq:energy.");
  await pane(page).locator(".cm-line", { hasText: "<eq:energy>" }).click();
  await page.getByRole("region", { name: "Equation properties" }).or(page.locator(".selected")).first().waitFor();
  // Nothing typed there changes it.
  await page.keyboard.type("zzz");
  await until(async () => (await page.locator("[data-status=saved]").innerText()) === "Saved", "nothing to save");
  assert.ok(!(await pane(page).innerText()).includes("zzz"));

  // What is typed on the page comes after a moment.
  await page.getByRole("button", { name: "End", exact: true }).click();
  await page.keyboard.press("End");
  await page.keyboard.type("ing");
  await isMarked(page, "= Ending");
  await page.close();
});

test("the LaTeX of the export is read, copied, and leads back to the page", async () => {
  const page = await opened(rig);
  await pane(page).getByRole("button", { name: "LaTeX", exact: true }).click();
  await isMarked(page, "\\section{End}");
  await until(() => seen(page), "the heading to be in view");
  await pane(page).getByText("Read-only: decker writes this text from the document.").waitFor();
  await pane(page).getByRole("button", { name: "Copy", exact: true }).click();
  await page.getByText("Source copied").waitFor();
  const copied = await page.evaluate(() => navigator.clipboard.readText());
  assert.match(copied, /^\\documentclass/);
  assert.match(copied, /\\label\{eq:energy\}[^]*\\section\{End\}\n\nSee \\hyperref\[eq:energy\]\{Equation~\(\\ref\*\{eq:energy\}\)\}\.\n\n\\end\{document\}\n$/);

  await pane(page).locator(".cm-line", { hasText: "See \\hyperref[eq:energy]{Equation~(\\ref*{eq:energy})}." }).click();
  await isMarked(page, "See \\hyperref[eq:energy]{Equation~(\\ref*{eq:energy})}.");
  await pane(page).locator(".cm-line", { hasText: "E = m c^2" }).click();
  await page.getByRole("region", { name: "Equation properties" }).or(page.locator(".selected")).first().waitFor();
  await page.keyboard.type("zzz");
  assert.ok(!(await pane(page).innerText()).includes("zzz"));

  await page.getByRole("button", { name: "End", exact: true }).click();
  await page.keyboard.press("End");
  await page.keyboard.type("ing");
  await isMarked(page, "\\section{Ending}");
  await page.close();
});

test("the menu of the page shows a place in the source", async () => {
  const { page } = await rig.open(LONG);
  const sheet = await page.locator(".sheet").first().boundingBox();
  await page.mouse.click(sheet.x + sheet.width / 4, sheet.y + sheet.height / 2, { button: "right" });
  await page.getByRole("menuitem", { name: "Show in source" }).click();
  await until(async () => /^Paragraph \d+ of \*many\*\.$/.test(await marked(page)), "a paragraph to be marked");
  // It can be in view before the panel goes to it, which happens at the next frame: scrolled
  // away sooner, the text would come back.
  const scroller = pane(page).locator(".cm-scroller");
  await until(() => scroller.evaluate((box) => box.scrollTop > 0), "the panel to go to it");
  await until(() => seen(page), "it to be in view");
  // Again, after the text was scrolled away.
  await scroller.evaluate((box) => (box.scrollTop = box.scrollHeight));
  await until(async () => !(await seen(page)), "the text to be scrolled away");
  await page.keyboard.press("Control+Shift+P");
  await page.getByRole("dialog").getByRole("textbox").fill("Show in source");
  await page.keyboard.press("Enter");
  await until(() => seen(page), "it to be in view again");
  await page.close();
});

test("the source stays where it was scrolled to while the cursor of the page stays", async () => {
  const { page } = await rig.open(LONG);
  await page.getByRole("button", { name: "End", exact: true }).click();
  await page.keyboard.press("End");
  await page.keyboard.type("ing");
  await page.keyboard.press("Control+Alt+s");
  await isMarked(page, "# Ending");
  await until(() => seen(page), "the end to be in view");
  await pane(page).locator(".cm-scroller").evaluate((box) => (box.scrollTop = 0));
  await until(async () => !(await seen(page)), "the text to be scrolled away");
  // The session says again what is shown, as it does when a dictionary comes.
  await page.keyboard.press("Control+s");
  await until(async () => (await page.locator("[data-status=saved]").innerText()) === "Saved", "it to be saved");
  await page.waitForTimeout(500);
  assert.equal(await seen(page), false, "the text went back to the cursor");
  await page.close();
});

test("a click in the text of the file goes to the page while it is edited", async () => {
  const page = await opened(rig);
  const line = pane(page).locator(".cm-line", { hasText: "Paragraph 59" });
  await line.click();
  await isMarked(page, "Paragraph 59 of *many*.");
  await page.keyboard.press("End");
  await page.keyboard.type(" More.");
  await until(async () => (await page.locator("[data-status=saved]").innerText()) === "Not saved", "the change");
  await pane(page).locator(".cm-line", { hasText: "# End" }).click();
  await isMarked(page, "# End");
  await page.close();
});

test("a paragraph inside a theorem is marked on its own, and leads to its place on the page", async () => {
  const text = "# Start\n\n::: theorem\nWater rises.\n\nAnd it falls.\n:::\n\nLast.\n";
  const { page } = await rig.open(text);
  await page.keyboard.press("Control+Alt+s");
  // The lines are marked whole: in Typst, the bracket of the theorem closes on the last.
  for (const [form, line] of [["decker", "And it falls."], ["Typst", "And it falls.]"], ["LaTeX", "And it falls."]]) {
    await pane(page).getByRole("button", { name: form, exact: true }).click();
    await pane(page).locator(".cm-line", { hasText: "And it falls." }).click({ position: { x: 40, y: 8 } });
    await isMarked(page, line);
    // The cursor of the page went there: the theorem around it is another thing.
    await pane(page).locator(".cm-line", { hasText: "Last." }).click();
    await isMarked(page, "Last.");
  }
  await page.close();
});

test("a find gone to right after a click in the source stays, though what was clicked is known later", async () => {
  // The pages ask what the block clicked is before they go to it: this answer comes half a second late.
  const page = await opened(rig, (page) => lateMessages(page, '"type":"Block"'));
  await isMarked(page, "# End");
  await pane(page).locator(".cm-content").click();
  await page.keyboard.press("Control+f");
  await page.keyboard.type("Paragraph 12");
  await page.keyboard.press("Enter");
  await isMarked(page, "Paragraph 12 of *many*.");
  await page.waitForTimeout(1000);
  assert.equal(await marked(page), "Paragraph 12 of *many*.");
  await page.close();
});

test("Ctrl+F in the source opens the one search bar there is, and Escape closes it", async () => {
  const page = await opened(rig);
  await pane(page).locator(".cm-content").click();
  await page.keyboard.press("Control+f");
  const bar = page.getByRole("search");
  await bar.waitFor();
  await until(async () => bar.evaluate((one) => one.contains(document.activeElement)), "the keyboard in the bar");
  assert.equal(await page.locator(".cm-panel").count(), 0, "none of the editor's own");
  await page.keyboard.type("Paragraph 12");
  await page.keyboard.press("Enter");
  await isMarked(page, "Paragraph 12 of *many*.");
  await page.keyboard.press("Escape");
  await until(async () => (await bar.count()) === 0, "the bar to close");
  // Nor do the other keys that search in the editor open one.
  await pane(page).locator(".cm-content").click();
  for (const key of ["F3", "Control+g", "Control+Alt+g"]) await page.keyboard.press(key);
  assert.equal(await page.locator(".cm-panel").count(), 0);
  await page.close();
});
