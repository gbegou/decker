// What is typed in the fields of the panels of decker Stage is never lost: neither to an answer that
// comes while one types, nor to a save asked with the keyboard still in the field, nor to the next field.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { after, before, test } from "node:test";
import { chosenAtOnce, clickedAfter, lostOf, savedInside, SEEN, slowly, typedMeanwhile, verySlowly } from "../../ui/e2e/fields.mjs";
import { lateMessages } from "../../ui/e2e/page.mjs";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** The sample, whose elements have names to be found by, a build of two fields and a table shown by steps. */
const named = (text) =>
  text
    // A title in italics has no field: it is edited in the source.
    .replace('title = "Why the sea *rises*"', 'title = "Why the sea rises"')
    .replace('type = "picture"\n', 'type = "picture"\nname = "The picture"\n')
    .replace('type = "table"\n', 'type = "table"\nname = "The table"\nreveal = { by = "rows", from = 1 }\n')
    .replace('shape = "Ellipse"\n', 'name = "The ellipse"\nshape = "Ellipse"\n')
    .replace('rotation = 15.0\n', 'rotation = 15.0\nname = "The drawing"\nreveal = { by = "steps", steps = 3, from = 1 }\n')
    .replace('stroke = { color = "#0b3d5c", width = 3.0 }\n', 'stroke = { color = "#0b3d5c", width = 3.0 }\nname = "The arrow"\n\n[[slides.elements.steps]]\nat = 1\nduration = 0.5\nopacity = 0.0\n');

/** Opens the third slide of the sample. */
async function open(prepare) {
  const opened = await rig.open(1, prepare, named);
  const { page } = opened;
  await page.locator("[data-slide-item]").nth(2).click();
  await page.locator("[data-layer]").filter({ hasText: "The table" }).waitFor();
  return opened;
}

/** Selects an element by its name, and gives its panel. */
async function panelOf(page, name) {
  await page.locator("[data-layer]").filter({ hasText: name }).getByRole("button").first().click();
  const panel = page.locator("[data-element-panel]");
  await until(async () => (await panel.locator('[data-field="name"]').inputValue().catch(() => "")) === name, `the panel of ${name}`);
  return panel;
}

/** The fields of each panel: its name, the element, how to find it, two values, and what the file then says. */
const FIELDS = [
  ["a place", "The ellipse", (panel) => panel.locator('[data-field="rect.x"]'), ["111", "222"], /rect = \[222\.0/],
  ["the width of a line", "The ellipse", (panel) => panel.locator("input.width").first(), ["4", "5"], /width = 5\.0/],
  ["a font", "The ellipse", (panel) => panel.locator('[data-field="font"]').first(), ["Fira Sans", "Libertinus Serif"], /Libertinus Serif/],
  ["the source of a picture", "The picture", (panel) => panel.locator('[data-field="picture.source"]'), ["flux.png", "other.png"], /source = "other\.png"/],
  ["the alt text of a picture", "The picture", (panel) => panel.locator('[data-field="picture.alt"]'), ["A tank", "A long tank"], /alt = "A long tank"/],
  ["the transparency", "The picture", (panel) => panel.locator('[data-field="transparency"]').last(), ["20", "40"], /opacity = 0\.6/],
  ["the header rows", "The table", (panel) => panel.getByLabel("Header rows"), ["0", "2"], /header_rows = 2/],
  ["the click of a reveal", "The table", (panel) => panel.locator("[data-reveal-from]"), ["2", "3"], /by = "rows"[,\s]+from = 3/],
  ["the steps of a drawing", "The drawing", (panel) => panel.locator("[data-reveal-steps]"), ["4", "5"], /steps = 5/],
  ["Typst code", "The drawing", (panel) => panel.locator('textarea[data-field="source"]'), ["#circle()", "#square()"], /source = "#square\(\)"/],
];
const wanted = FIELDS.filter(([name]) => !process.env.FIELD || name === process.env.FIELD);

test("a field of an element keeps what is typed while the answer to the change before arrives", async () => {
  const { page } = await open(slowly);
  const check = async (element, find, values) => typedMeanwhile(page, find(await panelOf(page, element)), values);
  assert.deepEqual(await lostOf(wanted, check), []);
  await page.close();
});

test("a field of an element is saved with the keyboard still in it", async () => {
  const lost = [];
  for (const [name, element, find, [, typed], inFile] of wanted) {
    const { page, file } = await open();
    const field = find(await panelOf(page, element));
    lost.push(...(await lostOf([[name]], () => savedInside(page, field, typed, async () => inFile.test(await readFile(file, "utf8"))))));
    await page.close();
  }
  assert.deepEqual(lost, []);
});

/** The fields of the slide and of the presentation, shown when nothing is selected. */
const OF_SLIDE = [
  ["the name of the slide", (page) => page.locator('[data-slide-panel] [data-field="name"]'), ["One", "Two"], /name = "Two"/],
  ["the section", (page) => page.locator('[data-slide-panel] [data-field="section"]'), ["Seas", "Oceans"], /section = "Oceans"/],
  ["the title", (page) => page.locator("[data-presentation-fields]").getByLabel("Title"), ["One", "Two"], /^title = "Two"/m],
  ["the date", (page) => page.locator("[data-presentation-fields]").getByLabel("Date"), ["2026", "2027"], /^date = "2027"/m],
];

test("the fields of a slide and of the presentation keep what is typed", async () => {
  const { page } = await open(slowly);
  assert.deepEqual(await lostOf(OF_SLIDE, (find, values) => typedMeanwhile(page, find(page), values)), []);
  await page.close();
});

test("the fields of a slide and of the presentation are saved with the keyboard still in them", async () => {
  const lost = [];
  for (const [name, find, [, typed], inFile] of OF_SLIDE) {
    const { page, file } = await open();
    lost.push(...(await lostOf([[name]], () => savedInside(page, find(page), typed, async () => inFile.test(await readFile(file, "utf8"))))));
    await page.close();
  }
  assert.deepEqual(lost, []);
});

test("two fields typed one right after the other both reach the file", async () => {
  const { page, file } = await open(slowly);
  /** Types in each field and leaves it at once. */
  const both = async (...list) => {
    for (const [field, value] of list) await field.fill(value);
    await page.keyboard.press("Tab");
    await page.waitForTimeout(2 * SEEN);
  };
  let panel = await panelOf(page, "The drawing");
  await both([panel.locator("[data-reveal-from]"), "2"], [panel.locator("[data-reveal-steps]"), "6"]);
  panel = await panelOf(page, "The arrow");
  await panel.locator("[data-step] .line").first().click();
  const step = (name) => panel.locator(`[data-step-details] [data-field="${name}"]`);
  await both([step("duration"), "2"], [step("delay"), "3"]);
  await page.keyboard.press("Control+s");
  await until(async () => (await page.locator("[data-status=saved]").innerText()) === "Saved", "the presentation to be saved");
  const text = await readFile(file, "utf8");
  assert.match(text, /by = "steps"[,\s]+steps = 6[,\s]+from = 2/, "the reveal");
  assert.match(text, /duration = 2\.0/, "the time a build takes");
  assert.match(text, /delay = 3\.0/, "the time before a build");
  await page.close();
});

test("a choice taken back before the first is answered is taken back in the file", async () => {
  const { page, file } = await open(slowly);
  await chosenAtOnce(page.locator("[data-slide-panel]").getByRole("combobox", { name: "Visibility" }), ["Talk only", "Talk and handout"]);
  const panel = await panelOf(page, "The ellipse");
  await chosenAtOnce(panel.getByRole("combobox", { name: /^Alignment/ }), ["Right", "Automatic"]);
  // The width gives the file something to be saved for, whatever becomes of the choices.
  await panel.locator("input.width").first().fill("7");
  await page.keyboard.press("Tab");
  await page.waitForTimeout(2 * SEEN);
  await page.keyboard.press("Control+s");
  await until(async () => /width = 7\.0/.test(await readFile(file, "utf8")), "the width in the file");
  const text = await readFile(file, "utf8");
  assert.doesNotMatch(text, /visibility = /, "the slide is in the talk and the handout");
  assert.doesNotMatch(text, /text = "Crest"\nalign/, "the words of the shape are aligned as before");
  await page.close();
});

test("the alignment of a column chosen right after its width keeps the width", async () => {
  const { page, file } = await open(slowly);
  await panelOf(page, "The table");
  const box = await page.locator("rect.frame.chosen").boundingBox();
  await page.mouse.dblclick(box.x + 14, box.y + 14);
  await page.locator("[data-cell-width]").fill("60");
  await page.keyboard.press("Tab");
  await chosenAtOnce(page.locator("[data-cell-align]"), ["Center"]);
  await page.waitForTimeout(2 * SEEN);
  await page.keyboard.press("Control+s");
  await until(async () => /0\.6\b/.test(await readFile(file, "utf8")), "the width in the file");
  await page.close();
});

test("undo in a field takes back what is typed there; from the menu, the change of the field", async () => {
  const { page, file } = await open();
  const panel = await panelOf(page, "The picture");
  const field = panel.locator('[data-field="picture.alt"]');
  const before = await field.inputValue();
  await field.focus();
  await page.keyboard.press("End");
  await page.keyboard.type(" at night");
  // The browser takes back what was typed there, some letters at a time.
  await until(async () => {
    await page.keyboard.press("Control+z");
    return (await field.inputValue()) === before;
  }, "the letters to be taken back in the field");
  await field.fill("A tank at night");
  await page.getByRole("menuitem", { name: "Edit", exact: true }).click();
  await page.locator("[data-menu-command=undo]").click();
  await until(async () => (await field.inputValue()) === before, "the alt text of before in the field");
  await page.getByRole("menuitem", { name: "Edit", exact: true }).click();
  await page.locator("[data-menu-command=redo]").click();
  await until(async () => (await field.inputValue()) === "A tank at night", "the alt text again");
  await page.keyboard.press("Control+s");
  await until(async () => /alt = "A tank at night"/.test(await readFile(file, "utf8")), "the alt text in the file");
  await page.close();
});

test("the name of a section and a cell of a chart are saved with the keyboard still in them, and Escape gives them up", async () => {
  const { page, file } = await open();
  const inFile = (pattern) => async () => pattern.test(await readFile(file, "utf8"));
  const rename = () => page.locator('[data-section="Tides"] [data-section-choose]').dblclick();
  const name = page.locator("[data-section-name]");
  await rename();
  await name.fill("Never");
  await name.press("Escape");
  await rename();
  assert.equal(await name.inputValue(), "Tides");
  assert.equal(await savedInside(page, name, "Moons", inFile(/section = "Moons"/)), null);

  await page.getByRole("menuitem", { name: "Insert", exact: true }).click();
  await page.locator("[data-menu-command=insertChart]").click();
  const cell = page.locator('[data-chart-cell="0,0"]');
  await cell.fill("9");
  await cell.press("Escape");
  assert.equal(await cell.inputValue(), "4");
  assert.equal(await savedInside(page, cell, "8.5", inFile(/\(\\?"A\\?", 8\.5, 2\)/)), null);
  assert.doesNotMatch(await readFile(file, "utf8"), /Never/);
  await page.close();
});

test("a click in a field right after F4 is where the keyboard stays", async () => {
  const { page } = await open(verySlowly);
  const field = (await panelOf(page, "The picture")).locator('[data-field="picture.alt"]');
  await clickedAfter(page, field);
  await page.close();
});

test("what is typed right after F4 in a field is on the slide, however late the session answers", async () => {
  const { page, file } = await rig.open(1, (page) => lateMessages(page, "", 400));
  await until(async () => (await page.locator("rect.frame[data-element]").count()) > 1, "the elements of the slide");
  // Typing starts the title, and the panel is that of its text.
  await page.keyboard.type("Zq");
  await page.locator("textarea[data-editing]").waitFor({ state: "attached" });
  const name = page.locator('[data-element-panel] [data-field="name"]');
  await name.waitFor();
  for (const [called, word] of [["First", " One"], ["Second", " Two"]]) {
    await name.click();
    await page.keyboard.press("Control+a");
    await page.keyboard.type(called);
    await page.keyboard.press("F4");
    // At once: the answer of the session is still on its way.
    await page.keyboard.type(word);
  }
  await page.keyboard.press("Control+s");
  await until(async () => {
    const text = await readFile(file, "utf8");
    return /Zq One Two/.test(text) && /name = "Second"/.test(text);
  }, "both words in the title and the second name");
  await page.close();
});
