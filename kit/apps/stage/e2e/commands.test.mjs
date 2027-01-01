// decker Stage from end to end: the commands of the Arrange, Format, Insert and Table menus
// that no other test runs, each on what is selected, and what each writes in the file.
//
// A command is run from the command palette, as a person finds it by its name; the
// presentation is then saved and read back from the disk.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** Three boxes of different sizes, one a different kind, on a slide with nothing else. */
const BOXES = `title = "Boxes"
width = 960.0
height = 540.0

[[slides]]

[[slides.elements]]
type = "shape"
rect = [100.0, 100.0, 100.0, 50.0]
fill = "#aa0000"

[[slides.elements]]
type = "shape"
rect = [250.0, 200.0, 80.0, 80.0]
fill = "#00aa00"

[[slides.elements]]
type = "text"
rect = [600.0, 300.0, 200.0, 100.0]

[[slides.elements.paragraphs]]
text = "three boxes"
`;

/** Runs a command of the page by its id, through the keys, the menus or the toolbar's button. */
async function run(page, title, command) {
  await page.getByRole("menuitem", { name: title, exact: true }).click();
  const item = page.locator(`[data-menu-command=${command}]`);
  assert.equal(await item.isEnabled(), true, `${command} can be done`);
  await item.click();
}

/** Clicks the middle of a box, by its place from the back. */
async function pick(page, at) {
  const box = await page.locator("rect.frame[data-element]").nth(at).boundingBox();
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
  await page.locator("[data-element-panel]").waitFor();
}

/** That nothing on the slides is in error: the problems open by themselves when there is one. */
async function typesets(page, what) {
  assert.equal(await page.locator(".problems .error, [data-problem=Error]").count(), 0, `${what} is typeset`);
}

/** The points of a ready-made shape. */
const points = (count) => ({ test: (text) => text.split("[[slides.elements.path]]").length - 1 === count });

/** Saves, when there is something to save, and gives the elements of the file: kind, place, and the rest as text. */
async function elements(page, file) {
  await page.keyboard.press("Control+s");
  await until(async () => (await page.locator("[data-status=saved]").innerText()) === "Saved", "the presentation to be saved");
  const text = await readFile(file, "utf8");
  return text.split("[[slides.elements]]").slice(1).map((one) => ({
    kind: one.match(/type = "(\w+)"/)[1],
    rect: one.match(/^rect = \[(.*)\]/m)[1].split(",").map(Number),
    text: one,
  }));
}

/** Waits until the file, saved, has elements that suit. */
async function settled(page, file, suits, what) {
  let last;
  try {
    return await until(async () => suits((last = await elements(page, file))) && last, what);
  } catch (error) {
    throw new Error(`${error.message}: ${JSON.stringify(last)}`);
  }
}

/** Opens the boxes with all three selected. */
async function boxes() {
  const opened = await rig.open(1, undefined, () => BOXES);
  await until(async () => (await opened.page.locator("rect.frame[data-element]").count()) === 3, "the three boxes");
  await opened.page.locator("[data-slide-item]").first().click();
  await pick(opened.page, 0);
  await run(opened.page, "Edit", "selectAllElements");
  return opened;
}

/** Aligning and distributing: the edge or the middle of each box, and what it must be. */
const ALIGNED = {
  alignLeft: ([x]) => x,
  alignCenter: ([x, , w]) => x + w / 2,
  alignRight: ([x, , w]) => x + w,
  alignTop: ([, y]) => y,
  alignMiddle: ([, y, , h]) => y + h / 2,
  alignBottom: ([, y, , h]) => y + h,
};

test("the six alignments line the boxes up by the edge they name, and undo puts each back", async () => {
  const { page, file } = await boxes();
  const before = (await elements(page, file)).map((one) => one.rect);
  for (const [command, edge] of Object.entries(ALIGNED)) {
    await run(page, "Arrange", command);
    const now = await settled(page, file, (all) => new Set(all.map((one) => edge(one.rect).toFixed(2))).size === 1, `${command} to line the boxes up`);
    now.forEach((one, at) => assert.deepEqual(one.rect.slice(2), before[at].slice(2), `${command} changes no size`));
    await page.keyboard.press("Control+z");
    await settled(page, file, (all) => all.every((one, at) => String(one.rect) === String(before[at])), `${command} to be undone`);
  }
  await page.close();
});

test("boxes distributed, rotated, flipped, sent back, locked and hidden are so in the file", async () => {
  const { page, file } = await boxes();
  await run(page, "Arrange", "distributeHorizontally");
  const gaps = (all, from, size) => {
    const sorted = all.map((one) => one.rect).sort((a, b) => a[from] - b[from]);
    return [1, 2].map((at) => (sorted[at][from] - sorted[at - 1][from] - sorted[at - 1][size]).toFixed(1));
  };
  await settled(page, file, (all) => new Set(gaps(all, 0, 2)).size === 1, "the same room between the boxes, across");
  await run(page, "Arrange", "distributeVertically");
  await settled(page, file, (all) => new Set(gaps(all, 1, 3)).size === 1, "the same room between the boxes, down");
  await run(page, "Arrange", "rotateRight");
  await settled(page, file, (all) => all.every((one) => /rotation = 90/.test(one.text)), "the boxes rotated");
  await run(page, "Arrange", "rotateLeft");
  await settled(page, file, (all) => all.every((one) => !/rotation = /.test(one.text)), "the boxes rotated back");
  // Flipped together: what was at the top of the three is at the bottom.
  const up = (await elements(page, file)).map((one) => one.rect);
  const edge = Math.min(...up.map((one) => one[1])) + Math.max(...up.map((one) => one[1] + one[3]));
  await run(page, "Arrange", "flipVertical");
  await settled(page, file, (all) => all.every((one, at) => Math.abs(one.rect[1] - (edge - up[at][1] - up[at][3])) < 0.1), "the boxes flipped");
  await page.keyboard.press("Control+z");
  await settled(page, file, (all) => all.every((one, at) => Math.abs(one.rect[1] - up[at][1]) < 0.1), "the boxes flipped back");

  // The first box alone, from the back to the front and back again.
  const first = (all) => all.findIndex((one) => one.text.includes("#aa0000"));
  await page.keyboard.press("Escape");
  await pick(page, 0);
  for (const [command, place] of [["bringForward", 1], ["bringToFront", 2], ["sendBackward", 1], ["sendToBack", 0]]) {
    await run(page, "Arrange", command);
    await settled(page, file, (all) => first(all) === place, `${command} to put the box at ${place}`);
  }
  await run(page, "Arrange", "lockElements");
  await settled(page, file, (all) => /locked = true/.test(all[0].text), "the box locked");
  await run(page, "Arrange", "lockElements");
  await settled(page, file, (all) => !/locked = true/.test(all[0].text), "the box free again");
  await run(page, "Arrange", "hideElements");
  await settled(page, file, (all) => /hidden = true/.test(all[0].text), "the box hidden");
  await page.close();
});

test("the style of a box is given to another; the boxes of one kind are selected together; a group comes apart", async () => {
  const { page, file } = await boxes();
  await page.keyboard.press("Escape");
  await pick(page, 0);
  await run(page, "Edit", "copyStyle");
  await pick(page, 1);
  await run(page, "Edit", "pasteStyle");
  await settled(page, file, (all) => /#aa0000/.test(all[1].text), "the second box in the color of the first");

  await run(page, "Edit", "selectSameKind");
  await run(page, "Arrange", "alignLeft");
  await settled(page, file, (all) => all[0].rect[0] === all[1].rect[0] && all[2].rect[0] === 600, "the two shapes moved, the text left alone");

  await run(page, "Arrange", "groupElements");
  await until(async () => (await elements(page, file)).length !== 3 || /children|elements/.test(await readFile(file, "utf8")), "the group");
  await run(page, "Arrange", "ungroupElements");
  const apart = await settled(page, file, (all) => all.length === 3, "the boxes apart again");
  assert.deepEqual(apart.map((one) => one.kind), ["shape", "shape", "text"]);
  await page.close();
});

/** What the Insert menu puts on the slide, by command: how its element is written in the file. */
const INSERTED = {
  insertRectangle: /type = "shape"/,
  insertEllipse: /shape = "ellipse"/i,
  insertLine: /shape = "line"/i,
  insertArrow: /arrow/i,
  insertTriangle: points(3),
  insertDiamond: points(4),
  insertPentagon: points(5),
  insertHexagon: points(6),
  insertCallout: points(7),
  insertSlideTable: /type = "table"/,
  insertTypstFigure: /type = "typst"/,
  insertCodeListing: /type = "typst"/,
  insertOutline: /type = "outline"/,
};

test("each thing of the Insert menu is put on the slide, typeset without an error, and undone", async () => {
  const { page, file } = await rig.open(1, undefined, () => BOXES);
  await until(async () => (await page.locator("rect.frame[data-element]").count()) === 3, "the three boxes");
  await page.locator("[data-slide-item]").first().click();
  for (const [command, written] of Object.entries(INSERTED)) {
    await run(page, "Insert", command);
    await settled(page, file, (all) => all.length === 4 && written.test(all[3].text), `${command} to add its element`);
    await typesets(page, command);
    // The keyboard may be in the new element: undo from the menu.
    await run(page, "Edit", "undo");
    await settled(page, file, (all) => all.length === 3, `${command} to be undone`);
  }
  await page.close();
});

test("the styles of letters reach the file from the Format menu, and are cleared", async () => {
  const { page, file } = await rig.open(1, undefined, () => BOXES);
  await until(async () => (await page.locator("rect.frame[data-element]").count()) === 3, "the three boxes");
  await pick(page, 2);
  for (const [command, written] of Object.entries({
    italic: "*three boxes*",
    underline: "underline",
    strike: "~~three boxes~~",
    code: "`three boxes`",
    subscript: /~three\\+ boxes~/,
    superscript: /\^three\\+ boxes\^/,
    smallCaps: /small/i,
  })) {
    await run(page, "Format", command);
    await settled(page, file, (all) => (written.test?.(all[2].text) ?? all[2].text.includes(written)), `${command} in the file`);
    await run(page, "Format", "clearStyle");
    await settled(page, file, (all) => /text = "three boxes"/.test(all[2].text), `${command} to be cleared`);
  }
  await page.close();
});

test("the rows and columns of a table are added where asked, taken out, joined and parted", async () => {
  const { page, file } = await rig.open(1, undefined, () => BOXES);
  await until(async () => (await page.locator("rect.frame[data-element]").count()) === 3, "the three boxes");
  await page.locator("[data-slide-item]").first().click();
  await run(page, "Insert", "insertSlideTable");
  await until(async () => (await page.locator("rect.frame[data-element]").count()) === 4, "the table");
  const table = page.locator("rect.frame[data-element]").nth(3);
  const box = await table.boundingBox();
  await page.mouse.dblclick(box.x + box.width / 6, box.y + box.height / 6);
  await page.locator("textarea.field").waitFor({ state: "attached" });
  await page.keyboard.type("corner");
  const size = (all) => all[3]?.text ?? "";
  const start = size(await settled(page, file, (all) => size(all).includes("corner"), "the word in the first cell"));
  for (const command of ["rowAbove", "rowBelow", "columnLeft", "columnRight", "removeColumn", "mergeRight", "mergeDown"]) {
    await run(page, "Table", command);
    const changed = await settled(page, file, (all) => size(all) !== start, `${command} to change the table`);
    if (command !== "removeColumn") assert.ok(size(changed).includes("corner"), `${command} keeps what is written`);
    await typesets(page, command);
    await run(page, "Edit", "undo");
    await settled(page, file, (all) => size(all) === start, `${command} to be undone`);
  }
  await run(page, "Table", "removeRow");
  await settled(page, file, (all) => !size(all).includes("corner"), "the first row gone");
  await page.close();
});

test("each panel of the View menu opens and closes, and the zoom comes back", async () => {
  const { page } = await boxes();
  for (const [command, pane] of Object.entries({
    toggleSorter: "sorter",
    toggleNotes: "notes",
    toggleInspector: "inspector",
    toggleSlideSource: "source",
    toggleReview: "review",
    toggleVersions: "versions",
    toggleProblems: "problems",
  })) {
    const shown = async () => (await page.locator(`[data-pane=${pane}]`).count()) > 0;
    const was = await shown();
    await run(page, "View", command);
    await until(async () => (await shown()) !== was, `${command} to change the window`);
    if (!was) assert.ok((await page.locator(`[data-pane=${pane}]`).innerText()).trim() !== "", `${pane} shows something`);
    await run(page, "View", command);
    await until(async () => (await shown()) === was, `${command} to change it back`);
  }
  await run(page, "Macros", "toggleMacros");
  await page.locator("[data-pane=macros]").waitFor();
  await run(page, "Macros", "toggleMacros");
  await page.locator("[data-pane=macros]").waitFor({ state: "detached" });

  const width = async () => (await page.locator(".sheet").first().boundingBox()).width;
  const start = await width();
  await run(page, "View", "zoomIn");
  await until(async () => (await width()) > start + 5, "a larger slide");
  await run(page, "View", "zoomReset");
  await until(async () => Math.abs((await width()) - start) < 1, "the slide as it was");
  await run(page, "View", "zoomOut");
  await until(async () => (await width()) < start - 5, "a smaller slide");
  await page.close();
});

test("the last command is done again, and the fields of the footer and the references have their commands", async () => {
  const { page, file } = await rig.open();
  const frames = page.locator("rect.frame[data-element]");
  const count = () => frames.count();
  // The canvas keeps the elements of the first slide for a moment after the click: counted
  // then, they are not those of the second.
  const first = await frames.first().getAttribute("data-element");
  await page.locator("[data-slide-item]").nth(1).click();
  await until(async () => (await count()) > 0 && (await frames.first().getAttribute("data-element")) !== first, "the elements of the slide");
  const before = await count();
  await run(page, "Insert", "insertEllipse");
  await until(async () => (await count()) === before + 1, "the ellipse");
  await run(page, "Edit", "repeatLast");
  await until(async () => (await count()) === before + 2, "another ellipse");

  const text = async () => {
    await page.keyboard.press("Control+s");
    return readFile(file, "utf8");
  };
  for (const [command, written] of [["insertDateField", /\{\{date\}\}/], ["insertFooterField", /\{\{presentation\}\}/]]) {
    const start = await text();
    await run(page, "Insert", command);
    await until(async () => {
      const now = await text();
      return now !== start && written.test(now);
    }, `${command} in the file`);
    await typesets(page, command);
  }
  const slides = await page.locator("[data-slide-item]").count();
  await run(page, "Slide", "newReferencesSlide");
  await until(async () => (await page.locator("[data-slide-item]").count()) === slides + 1, "the slide of references");
  await until(async () => /type = "references"/.test(await text()), "the references in the file");
  await page.close();
});

test("the menus are in the order of decker Write's, and Review has the spelling and the languages", async () => {
  const { page } = await boxes();
  const titles = await page.getByRole("menubar").getByRole("menuitem").allInnerTexts();
  assert.deepEqual(titles.map((title) => title.trim()), ["File", "Edit", "Insert", "Format", "Slide", "Table", "Arrange", "Review", "View", "Macros", "Help"]);
  await page.getByRole("menuitem", { name: "Review", exact: true }).click();
  const items = await page.locator("[data-menu-command]").evaluateAll((all) => all.map((one) => one.dataset.menuCommand));
  assert.deepEqual(items, ["nextMisspelt", "previousMisspelt", "toggleSpelling", "languageSelection", "languageTextBox", "languagePresentation"]);
  await page.keyboard.press("Escape");
  await page.close();
});

test("in a small window the slide keeps its room, and Properties shows once the person wants it there", async () => {
  const small = { width: 640, height: 360 };
  const { page, folder } = await rig.open(1, (made) => made.setViewportSize(small));
  const panel = page.locator("[data-pane=inspector]");
  assert.equal(await panel.count(), 0, "it starts closed");
  await run(page, "View", "toggleInspector");
  await panel.waitFor();
  // The choice is kept for the next time, in the same browser.
  await page.reload();
  await page.waitForSelector(".sheet img");
  await panel.waitFor();
  await panel.locator("[data-close-panel]").click();
  await page.reload();
  await page.waitForSelector(".sheet img");
  assert.equal(await panel.count(), 0, "closed by the person, it stays so");
  // F4 still brings it for once, and a large window has it from the start.
  await page.keyboard.press("F4");
  await panel.waitFor();
  await page.close();
  const large = await rig.openAt(folder);
  await large.locator("[data-pane=inspector]").waitFor();
  await large.close();
});
