// What is pressed right after a shortcut that opens a box or a field, or that puts a slide or a text box in, on
// a slow machine: it goes there, and never in the text behind (`ui/src/document/order.ts`).

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { after, before, test } from "node:test";
import { slowly } from "../../ui/e2e/fields.mjs";
import { lettersLost, noting } from "../../ui/e2e/shortcuts.mjs";
import { start, until } from "./harness.mjs";

let rig;
before(async () => (rig = await start()));
after(() => rig?.stop());

const TALK = `title = "Waves"
bibliography = ["references.bib"]
width = 960.0
height = 540.0

[[slides]]

[[slides.elements]]
type = "text"
rect = [60.0, 40.0, 840.0, 80.0]

[[slides.elements.paragraphs]]
text = "Tank"
`;

/** Opens the talk on a slow machine and presses keys one right after the other, the caret at the end of its text; `=` starts letters to type. */
async function pressed(...keys) {
  const opened = await rig.open(1, slowly, () => TALK);
  await typingIn(opened.page);
  for (const key of keys) await (key.startsWith("=") ? opened.page.keyboard.type(key.slice(1)) : opened.page.keyboard.press(key));
  return opened;
}

/** Puts the caret at the end of the text of the slide, and waits until the window knows. */
async function typingIn(page) {
  await page.locator("svg.overlay").first().waitFor();
  const box = await page.locator("rect.frame[data-element]").first().boundingBox();
  await page.mouse.dblclick(box.x + 60, box.y + 20);
  await page.locator("textarea[data-editing]").waitFor({ state: "attached" });
  await page.keyboard.press("Control+End");
  await page.waitForTimeout(1200);
}

/** Saves until the texts of the slides are what they must be. */
async function reads({ page, file }, wanted) {
  let last;
  await until(async () => {
    await page.keyboard.press("Control+s");
    await page.waitForTimeout(300);
    last = [...(await readFile(file, "utf8")).split("[[slides]]").slice(1).join("").matchAll(/^text = "(.*)"$/gm)].map((one) => one[1]);
    return JSON.stringify(last) === JSON.stringify(wanted);
  }, "the texts").catch(() => assert.deepEqual(last, wanted));
  await page.close();
}

test("a new slide has the letters pressed at once in its title", async () => {
  // The ordinary layout of the sample has no places: it gets those of its theme.
  const ordinary = 'name = "Title and content"\ntheme = "Ocean"\n';
  const places = '\n[[layouts.placeholders]]\nname = "title"\n\n[[layouts.placeholders]]\nname = "body"\n';
  const { page, file } = await rig.open(1, slowly, (text) => text.replace(ordinary, ordinary + places));
  await page.locator("svg.overlay").first().waitFor();
  for (const key of ["Control+Shift+n", "Z", "e", "b", "r", "a"]) await page.keyboard.press(key);
  await until(async () => {
    await page.keyboard.press("Control+s");
    await page.waitForTimeout(300);
    return /\[\[slides\]\]\s+layout = "Title and content"[^]*?text = "Zebra"/.test(await readFile(file, "utf8"));
  }, "the title of the new slide");
  const text = await readFile(file, "utf8");
  assert.equal(text.split("Zebra").length, 2, "the letters are nowhere else");
  await page.close();
});

test("a new text box has the letters pressed at once, and Enter starts its second paragraph", async () => {
  await reads(await pressed("=s", "Control+Shift+t", "=ab", "Enter", "=cd"), ["Tanks", "ab", "cd"]);
});

test("F1: nothing typed goes in the text behind the keyboard shortcuts, and Escape closes them", async () => {
  await reads(await pressed("=s", "F1", "=find", "Enter", "Escape", "=r"), ["Tanksr"]);
});

test("Link: the address, then Enter", async () => {
  await reads(await pressed("Control+Shift+ArrowLeft", "Control+k", "=a.org", "Enter"), ["[Tank](https://a.org)"]);
});

test("Formula: Enter and Escape go back to the text, where one goes on", async () => {
  for (const last of ["Enter", "Escape"]) await reads(await pressed("= ", "Control+m", "=b", last, "= z"), ["Tank $b$ z"]);
});

test("Citation: Enter takes the work of the list, which comes later, and one goes on", async () => {
  await reads(await pressed("= ", "Control+Shift+r", "=knu", "Enter", "= z"), ["Tank [@knuth1984] z"]);
});

test("Settings: Tab goes past the first field", async () => {
  const { page } = await pressed("Control+,", "Tab", "=x");
  await page.getByRole("dialog").waitFor();
  const first = page.getByRole("dialog").locator("input").first();
  await page.waitForTimeout(500);
  assert.doesNotMatch(await first.inputValue(), /x/);
  assert.equal(await first.evaluate((field) => field === document.activeElement), false);
  await page.close();
});

test("the palette asked for right after a new slide has the keys pressed next", async () => {
  const { page } = await pressed("Control+Shift+n", "Control+Shift+P", "=duplicate slide", "Enter");
  await until(async () => (await page.locator("[data-slide-item]").count()) === 3, "the new slide and its copy");
  await page.close();
});

test("Close: Enter saves, Escape stays, and nothing is typed in the slide the question is about", async () => {
  const { page, file } = await pressed("=s", "Control+w", "Enter");
  await page.getByRole("button", { name: "New presentation…" }).waitFor();
  assert.match(await readFile(file, "utf8"), /^text = "Tanks"$/m);
  await page.close();
  await reads(await pressed("=s", "Control+w", "=lost", "Escape", "=r"), ["Tanksr"]);
});

test("Present: the keys are for the slides shown, and Escape goes back to the text", async () => {
  await reads(await pressed("=s", "Control+Enter", "=n", "Escape", "=r"), ["Tanksr"]);
});

test("Repeat a formula box: its source is typed in its field", async () => {
  const { page, file } = await rig.open(1, slowly, () => TALK);
  await page.locator("svg.overlay").first().waitFor();
  await page.locator("[data-canvas]").focus();
  await page.keyboard.press("Control+m");
  await page.keyboard.type("a");
  await page.keyboard.press("Escape");
  await page.waitForTimeout(1200);
  await page.keyboard.press("Control+y");
  await page.keyboard.type("b");
  await page.keyboard.press("Enter");
  await until(async () => {
    await page.keyboard.press("Control+s");
    await page.waitForTimeout(300);
    return (await readFile(file, "utf8")).split("[[slides]]")[1].match(/source = "(.*)"/g)?.join() === 'source = "a",source = "b"';
  }, "the two formulas").catch(async () => assert.fail(await readFile(file, "utf8")));
  await page.close();
});

test("no shortcut that opens something leaves the letters pressed next in the text", async () => {
  const lost = await lettersLost("stage", async () => {
    const { page } = await rig.open(1, noting, () => TALK);
    await typingIn(page);
    await page.keyboard.type(" teh end");
    await page.keyboard.press("Control+Shift+ArrowLeft");
    await page.waitForTimeout(1500);
    return page;
  });
  assert.deepEqual(lost, []);
});

test("Escape right after Ctrl+Z puts down the tool that edits the points of a curve", async () => {
  const { page } = await rig.open(1, slowly, () => TALK);
  await page.locator("svg.overlay").first().waitFor();
  const menu = async (title, command) => {
    await page.getByRole("menuitem", { name: title, exact: true }).click();
    await page.locator(`[data-menu-command=${command}]`).click();
  };
  const tool = page.locator("[data-path-tool]");
  await menu("Insert", "insertPath");
  await tool.waitFor();
  const sheet = await page.locator("[data-canvas] .sheet").first().boundingBox();
  for (const [x, y] of [[0.3, 0.6], [0.5, 0.8], [0.7, 0.6]]) await page.mouse.click(sheet.x + x * sheet.width, sheet.y + y * sheet.height);
  await page.keyboard.press("Enter");
  await until(async () => (await page.locator("rect.frame[data-element]").count()) === 2, "the curve");
  await page.waitForTimeout(1200);
  await menu("Arrange", "editPoints");
  await tool.waitFor();
  await page.waitForTimeout(600);
  for (const key of ["Tab", "Delete", "Control+z", "Escape"]) await page.keyboard.press(key);
  await until(async () => (await tool.count()) === 0, "the tool put down");
  await page.close();
});
