// decker Stage from end to end: what a person does in the window, and what it leaves
// in the presentation's file.
//
// Every test opens a fresh copy of the sample presentation
// (kit/crates/decker-typeset/tests/samples/talk): three slides, the second with clicks,
// the third with a picture, a table, shapes and a group.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtemp, readFile, stat } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { lateMessages, latePages } from "../../ui/e2e/page.mjs";
import { start, until } from "./harness.mjs";

/** The text of a file inside a `.dks` presentation file (a zip), read with the system `unzip`. */
const inside = (file, name) => execFileSync("unzip", ["-p", file, name], { encoding: "utf8" });

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** The text of the status bar's part with a name. */
const status = (page, name) => page.locator(`[data-status=${name}]`).innerText();

/** The ids of the slides, in the order of the sorter. */
const slides = (page) => page.locator("[data-slide-item]").evaluateAll((items) => items.map((item) => item.dataset.slideItem));

/** The top-level elements of the slide shown, back to front. */
const elements = (page) => page.locator("rect.frame[data-element]").evaluateAll((all) => all.map((one) => one.dataset.element));

/** Saves with the keyboard and waits for the file to be written. */
async function save(page) {
  await until(async () => (await status(page, "saved")) === "Not saved", "the change to be shown");
  await page.keyboard.press("Control+s");
  await until(async () => (await status(page, "saved")) === "Saved", "the presentation to be saved");
}

/** Picks a command in a menu of the menu bar, named by its id. */
async function menu(page, title, command) {
  await page.getByRole("menuitem", { name: title, exact: true }).click();
  await page.locator(`[data-menu-command=${command}]`).click();
}

/** The middle of an element on the canvas, in the page. */
async function middleOf(page, element) {
  const box = await page.locator(`rect.frame[data-element="${element}"]`).boundingBox();
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
}

/** Shows a slide by its rank (0 is the first) through the sorter. */
async function showSlide(page, rank) {
  const id = (await slides(page))[rank];
  await page.locator(`[data-slide-item="${id}"]`).click();
  await page.waitForSelector(`.sheet[data-slide="${id}"] img`);
  await until(async () => (await elements(page)).length > 0, "the elements of the slide");
}

/**
 * The places of the elements of the file that have a line, as `[x, y, width, height]`.
 * `line` is a line of the element's table in presentation.toml, such as `shape = "Arrow"`.
 */
function rectOf(toml, line) {
  const block = toml.split("[[slides.elements]]").find((one) => one.includes(line));
  assert.ok(block, `no element with ${line}`);
  const rect = /^rect = \[([^\]]*)\]/m.exec(block);
  return rect[1].split(",").map(Number);
}

/** The arrow of the third slide: shows that slide and selects the arrow, its fifth element. */
async function selectArrow(page) {
  await showSlide(page, 2);
  // Title, picture, table, ellipse, arrow, Typst, group.
  const arrow = (await elements(page))[4];
  const middle = await middleOf(page, arrow);
  await page.mouse.click(middle.x, middle.y);
  await page.waitForSelector(`[data-element-panel="${arrow}"]`);
  return arrow;
}

test("a presentation opens with its slides", async () => {
  const { page } = await rig.open();
  assert.equal(await status(page, "slides"), "3 slides");
  assert.equal(await status(page, "shown"), "Slide 1 of 3");
  assert.equal(await status(page, "saved"), "Saved");
  assert.equal((await slides(page)).length, 3);
  // Every slide has its picture in the sorter.
  await until(async () => (await page.locator("[data-slide-item] img").count()) === 3, "the pictures of the slides");
  // The notes of the first slide show under it.
  assert.equal(await page.locator("[data-notes]").inputValue(), "Start with the photograph.");
  await page.close();
});

test("an element is selected and moved by dragging, then nudged, and its place is saved", async () => {
  const { page, file } = await rig.open();
  const arrow = await selectArrow(page);
  assert.deepEqual(rectOf(await readFile(file, "utf8"), 'shape = "Arrow"'), [580, 320, 120, 80]);
  // The arrow is dragged to the left and down.
  const middle = await middleOf(page, arrow);
  await page.mouse.move(middle.x, middle.y);
  await page.mouse.down();
  await page.mouse.move(middle.x - 60, middle.y + 50, { steps: 8 });
  await page.mouse.up();
  const left = page.locator('[data-field="rect.x"]');
  await until(async () => Number(await left.inputValue()) < 560, "the arrow to move left");
  const dragged = Number(await left.inputValue());
  // Shift and an arrow key nudge it by ten points.
  await page.keyboard.press("Shift+ArrowRight");
  await until(async () => Number(await left.inputValue()) === dragged + 10, "the nudge");
  await save(page);
  const [x, y, width, height] = rectOf(await readFile(file, "utf8"), 'shape = "Arrow"');
  // A field shows a hundredth of a point; the file has the number whole.
  const same = (one, other) => assert.ok(Math.abs(one - other) < 0.01, `${one} is not ${other}`);
  same(x, dragged + 10);
  same(y, Number(await page.locator('[data-field="rect.y"]').inputValue()));
  assert.ok(y > 330, `the arrow went down (${y})`);
  // Moving does not change the size.
  assert.deepEqual([width, height], [120, 80]);
  await page.close();
});

test("a slide is added, moved, deleted, and all of it undone and redone", async () => {
  const { page, file } = await rig.open();
  const [first, second, third] = await slides(page);
  await page.locator("[data-command=newSlide]").click();
  await until(async () => (await slides(page)).length === 4, "a fourth slide");
  // The new slide comes after the slide shown, and is shown.
  const added = (await slides(page))[1];
  assert.ok(![first, second, third].includes(added));
  assert.equal(await status(page, "shown"), "Slide 2 of 4");

  // The third slide is dragged above the first one in the sorter.
  const from = await page.locator(`[data-slide-item="${third}"]`).boundingBox();
  const to = await page.locator(`[data-slide-item="${first}"]`).boundingBox();
  await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2);
  await page.mouse.down();
  await page.mouse.move(to.x + to.width / 2, to.y + 4, { steps: 10 });
  await page.mouse.up();
  await until(async () => (await slides(page))[0] === third, "the third slide to come first");
  assert.deepEqual(await slides(page), [third, first, added, second]);

  // The new slide is deleted from the sorter, with the Delete key.
  await page.locator(`[data-slide-item="${added}"]`).click();
  await page.keyboard.press("Delete");
  await until(async () => (await slides(page)).length === 3, "the new slide to go");
  assert.deepEqual(await slides(page), [third, first, second]);

  // Undo brings it back, redo takes it away again.
  await page.locator("[data-command=undo]").click();
  await until(async () => (await slides(page)).length === 4, "the slide to come back");
  await page.locator("[data-command=redo]").click();
  await until(async () => (await slides(page)).length === 3, "the slide to go again");
  // Two more undos put the slides back in their first order.
  await page.locator("[data-command=undo]").click();
  await page.locator("[data-command=undo]").click();
  await until(async () => (await slides(page))[0] === first, "the first order");
  assert.deepEqual(await slides(page), [first, added, second, third]);

  await save(page);
  const toml = await readFile(file, "utf8");
  assert.equal(toml.match(/^\[\[slides\]\]$/gm).length, 4);
  await page.close();
});

test("a text box is added and typed in, and its text is saved", async () => {
  const { page, file } = await rig.open();
  await showSlide(page, 2);
  const before = (await elements(page)).length;
  await page.locator("[data-command=insertTextBox]").click();
  // The new box has a caret: what is typed goes into it.
  const editor = page.locator("[data-editing]");
  await editor.waitFor();
  await page.keyboard.type("Waves break");
  await page.keyboard.press("Enter");
  await page.keyboard.type("on the shore");
  await page.keyboard.press("Escape");
  await until(async () => (await editor.count()) === 0, "the text to be left");
  assert.equal((await elements(page)).length, before + 1);
  await save(page);
  const toml = await readFile(file, "utf8");
  assert.match(toml, /text = "Waves break"\n/);
  assert.match(toml, /text = "on the shore"\n/);

  // A double click on the box types in it again, on the slide itself: the caret is drawn.
  const box = (await elements(page)).at(-1);
  const middle = await middleOf(page, box);
  await page.mouse.dblclick(middle.x, middle.y);
  await editor.waitFor();
  await page.locator("line[data-caret]").waitFor({ state: "attached" });
  await page.keyboard.press("Control+End");
  await page.keyboard.type(" at night");
  await page.keyboard.press("Escape");
  await save(page);
  assert.match(await readFile(file, "utf8"), /text = "on the shore at night"\n/);
  await page.close();
});

/** Where the caret is drawn on the screen: the middle of its line. */
async function caretAt(page) {
  const caret = page.locator("line[data-caret]");
  // A caret is a line without width, which is never "visible" to the browser; and it is
  // drawn anew each time it moves, so it may be gone between two questions.
  const box = await until(() => caret.boundingBox({ timeout: 1000 }).catch(() => null), "the caret");
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
}

/** Waits until the caret is drawn somewhere else than at a point. */
async function caretMoved(page, from) {
  await until(async () => {
    const now = await caretAt(page);
    return Math.abs(now.x - from.x) > 1 || Math.abs(now.y - from.y) > 1;
  }, "the caret to move");
}

/** Shows the second slide and starts typing in its title ("The moon *pulls*"), by a double click. */
async function typeInTitle(page) {
  await showSlide(page, 1);
  const title = (await elements(page))[0];
  const middle = await middleOf(page, title);
  await page.mouse.dblclick(middle.x, middle.y);
  await page.locator(`[data-editing="${title}"]`).waitFor();
  await caretAt(page);
  return title;
}

test("letters are typed at the caret, which the arrows move through the text", async () => {
  const { page, file } = await rig.open();
  await typeInTitle(page);
  let before = await caretAt(page);
  await page.keyboard.press("Home");
  await caretMoved(page, before);
  await page.keyboard.type("See: ");
  // Four places to the right: after "The ".
  before = await caretAt(page);
  for (let step = 0; step < 4; step++) await page.keyboard.press("ArrowRight");
  await caretMoved(page, before);
  await page.keyboard.type("full ");
  await page.keyboard.press("Escape");
  await until(async () => (await page.locator("[data-editing]").count()) === 0, "the text to be left");
  await save(page);
  assert.match(await readFile(file, "utf8"), /text = "See: The full moon \*pulls\*"\n/);
  await page.close();
});

test("a word chosen by a double click is made bold, and the file says so", async () => {
  const { page, file } = await rig.open();
  await typeInTitle(page);
  // The caret goes into "moon": the start of the line, then five places on.
  let before = await caretAt(page);
  await page.keyboard.press("Home");
  await caretMoved(page, before);
  // One key at a time, each answered before the next: waiting only for the caret to move
  // after six keys read it after the first one when the session was slow, and the double
  // click then chose "The".
  for (let step = 0; step < 6; step++) {
    before = await caretAt(page);
    await page.keyboard.press("ArrowRight");
    await caretMoved(page, before);
  }
  const inMoon = await caretAt(page);
  await page.mouse.dblclick(inMoon.x, inMoon.y);
  // The word is selected: a box is drawn behind its letters.
  await until(async () => (await page.locator("rect.letters").count()) === 1, "the word to be selected");
  await page.keyboard.press("Control+b");
  await until(async () => (await page.locator(`[data-command="bold"][aria-pressed="true"]`).count()) === 1, "bold to be on");
  await save(page);
  assert.match(await readFile(file, "utf8"), /text = "The \*\*moon\*\* \*pulls\*"\n/);
  await page.close();
});

test("a rotated box is typed in on the slide, and undo and redo take the typing back and forth", async () => {
  const { page, file } = await rig.open();
  await showSlide(page, 1);
  const title = (await elements(page))[0];
  const middle = await middleOf(page, title);
  await page.mouse.click(middle.x, middle.y);
  const rotation = page.locator('[data-field="rotation"]');
  await rotation.fill("20");
  await rotation.press("Enter");
  await until(async () => ((await page.locator(`rect.frame[data-element="${title}"]`).getAttribute("transform")) ?? "").startsWith("rotate(20"), "the box to turn");
  // A double click on its middle types in it; the caret is drawn rotated with the box.
  await page.mouse.dblclick(middle.x, middle.y);
  await page.locator(`[data-editing="${title}"]`).waitFor();
  assert.match(await page.locator(`g[data-text="${title}"]`).getAttribute("transform"), /^rotate\(20 /);
  const before = await caretAt(page);
  await page.keyboard.press("Home");
  await caretMoved(page, before);
  await page.keyboard.type("Now ");
  await save(page);
  assert.match(await readFile(file, "utf8"), /text = "Now The moon \*pulls\*"\n/);
  // Undo takes the four letters back in one step; redo brings them again.
  await page.keyboard.press("Control+z");
  await save(page);
  assert.match(await readFile(file, "utf8"), /text = "The moon \*pulls\*"\n/);
  await page.keyboard.press("Control+Shift+z");
  await save(page);
  assert.match(await readFile(file, "utf8"), /text = "Now The moon \*pulls\*"\n/);
  await page.close();
});

test("an element is resized by a handle, duplicated, and deleted", async () => {
  const { page, file } = await rig.open();
  await selectArrow(page);
  const count = (await elements(page)).length;
  // The handle at the bottom right corner is pulled out.
  const corner = await page.locator('rect.handle[data-handle="se"]').boundingBox();
  await page.mouse.move(corner.x + corner.width / 2, corner.y + corner.height / 2);
  await page.mouse.down();
  await page.mouse.move(corner.x + 50, corner.y + 30, { steps: 6 });
  await page.mouse.up();
  const width = page.locator('[data-field="rect.width"]');
  await until(async () => Number(await width.inputValue()) > 120, "the arrow to grow");
  await save(page);
  const [x, y, wide, high] = rectOf(await readFile(file, "utf8"), 'shape = "Arrow"');
  // The opposite corner stays where it was.
  assert.deepEqual([x, y], [580, 320]);
  assert.ok(wide > 120 && high > 80, `the arrow grew (${wide} × ${high})`);

  await page.keyboard.press("Control+d");
  await until(async () => (await elements(page)).length === count + 1, "a copy of the arrow");
  await page.keyboard.press("Delete");
  await until(async () => (await elements(page)).length === count, "the copy to go");
  await page.close();
});

test("a property changed in the inspector changes the element in the file", async () => {
  const { page, file } = await rig.open();
  await selectArrow(page);
  const width = page.locator('[data-field="rect.width"]');
  await width.fill("200");
  await width.press("Enter");
  await save(page);
  assert.deepEqual(rectOf(await readFile(file, "utf8"), 'shape = "Arrow"'), [580, 320, 200, 80]);
  // The selection outline follows the new width.
  assert.equal(await width.inputValue(), "200");
  await page.close();
});

test("the notes of a slide are typed under it and saved", async () => {
  const { page, file } = await rig.open();
  const notes = page.locator("[data-notes]");
  await notes.fill("Start with the photograph.\nThen the moon.");
  await notes.blur();
  await save(page);
  // Notes are one text: a new line in them is a line break, written `\` at the end of a
  // line in a multi-line string.
  assert.match(await readFile(file, "utf8"), /notes = '''\nStart with the photograph.\\\nThen the moon.'''/);
  await page.close();
});

test("present mode goes from click to click and slide to slide, and Escape leaves it", async () => {
  const { page } = await rig.open();
  const [first, second] = await slides(page);
  await showSlide(page, 1);
  // Mod+Enter presents in the window; F5 presents with decker Talk (the next test).
  await page.keyboard.press("Control+Enter");
  const screen = page.locator("[data-present]");
  await screen.waitFor();
  await page.waitForSelector("[data-present] img");
  // The presentation starts at the slide shown. Its body appears at click 1, its formula at click 2.
  assert.equal(await screen.getAttribute("data-moment"), `${second}:0`);
  await page.keyboard.press("ArrowRight");
  await until(async () => (await screen.getAttribute("data-moment")) === `${second}:1`, "the first click");
  await page.keyboard.press("Space");
  await until(async () => (await screen.getAttribute("data-moment")) === `${second}:2`, "the second click");
  await page.keyboard.press("ArrowRight");
  await until(async () => (await screen.getAttribute("data-moment")) !== `${second}:2`, "the next slide");
  // Back to the first slide, with Home.
  await page.keyboard.press("Home");
  await until(async () => (await screen.getAttribute("data-moment")) === `${first}:0`, "the first slide");
  await page.keyboard.press("Escape");
  await until(async () => (await screen.count()) === 0, "present mode to end");
  await page.close();
});

test("Tab does not take the keyboard to what is behind the slides presented", async () => {
  const { page, file } = await rig.open();
  const text = await readFile(file, "utf8");
  const [first] = await slides(page);
  await page.locator("rect.frame[data-element]").first().dblclick({ force: true });
  await until(() => page.evaluate(() => document.activeElement.matches("textarea.field")), "the text to be typed in");
  await page.keyboard.press("Control+Enter");
  const screen = page.locator("[data-present]");
  await screen.waitFor();
  for (const key of ["Tab", "Tab", "a", "Control+b", "Shift+Tab", "Home"]) await page.keyboard.press(key);
  assert.equal(await screen.getAttribute("data-moment"), `${first}:0`);
  await page.keyboard.press("Escape");
  await until(async () => (await screen.count()) === 0, "one Escape to end it");
  assert.equal(await page.evaluate(() => document.activeElement.matches("textarea.field")), true, "back in the text");
  await page.waitForTimeout(300);
  assert.equal(await page.locator("[data-status=saved]").innerText(), "Saved", "nothing was typed behind it");
  assert.equal(await readFile(file, "utf8"), text);
  await page.close();
});

test("F5 presents with decker Talk from the first slide, Shift+F5 from the slide shown", async () => {
  const { page } = await rig.open();
  const [, second] = await slides(page);
  await showSlide(page, 1);
  // In a browser decker Talk is a page of its own, which follows this session on the same
  // `decker serve` (talk's e2e/pdf.test.mjs tests it presenting so). The address the tab
  // would open is caught here, as no Talk page runs beside these tests.
  await page.evaluate(() => {
    window.open = (address) => {
      window.talkOpened = address;
      return window;
    };
  });
  const talkAddress = async (key) => {
    await page.evaluate(() => (window.talkOpened = null));
    await page.keyboard.press(key);
    const address = await until(() => page.evaluate(() => window.talkOpened), "the page of decker Talk");
    return new URL(address).searchParams;
  };
  const fromStart = await talkAddress("F5");
  assert.ok(Number(fromStart.get("follow")) > 0);
  assert.equal(fromStart.get("from"), null);
  const fromHere = await talkAddress("Shift+F5");
  assert.equal(fromHere.get("from"), String(second));
  await page.close();
});

test("exports write a PDF of the handout, of the talk and of the notes, a PowerPoint file and pictures", async () => {
  const { page } = await rig.open();
  const out = await mkdtemp(join(tmpdir(), "decker-stage-export-"));
  for (const [command, name, slides] of [
    ["exportPdf", "slides.pdf", "Slides"],
    ["exportPdf", "clicks.pdf", "Clicks"],
    ["exportPdf", "notes.pdf", "Notes"],
    ["exportPowerPoint", "talk.pptx"],
    ["exportPng", "pictures"],
  ]) {
    const path = join(out, name);
    page.once("dialog", (dialog) => dialog.accept(path));
    await menu(page, "File", command);
    if (slides) {
      const box = page.locator("[data-pdf-dialog]");
      await box.locator('[data-field="slide-pages"]').selectOption(slides);
      await box.getByRole("button", { name: "Export…" }).click();
    } else {
      // A presentation always has two editions: which one is asked.
      await page.locator("[data-edition-box]").getByRole("button", { name: "Export…" }).click();
    }
    await until(() => stat(path).then((found) => found.size > 0, () => false), `${name} to be written`, 20000);
    await page.locator(".question", { hasText: path }).getByRole("button", { name: "Close" }).click();
  }
  // The PDF of the clicks has a page for every click: more pages than slides.
  const pagesOf = async (name) => ((await readFile(join(out, name), "latin1")).match(/\/Type\s*\/Page[^s]/g) ?? []).length;
  assert.equal(await pagesOf("slides.pdf"), 3);
  assert.ok((await pagesOf("clicks.pdf")) > 3);
  assert.equal(await pagesOf("notes.pdf"), 3);
  // A PowerPoint file is a zip archive.
  assert.equal((await readFile(join(out, "talk.pptx"))).subarray(0, 2).toString(), "PK");
  await page.close();
});

test("the start screen makes a new presentation and opens it", async () => {
  const page = await rig.startScreen();
  const folder = join(await mkdtemp(join(tmpdir(), "decker-stage-new-")), "tides");
  page.once("dialog", (dialog) => dialog.accept(folder));
  // With the key it has in the menus.
  await page.locator("[aria-keyshortcuts='Ctrl+N']").waitFor();
  await page.keyboard.press("Control+n");
  await page.waitForSelector(".sheet img");
  assert.equal(await status(page, "slides"), "1 slide");
  // No ending was typed: `.dks` is added and the presentation is one file.
  const file = `${folder}.dks`;
  await until(async () => (await stat(file).catch(() => ({ size: 0 }))).size > 0, "the file to be made");
  // It has no title yet: the box for it says so, and takes one click.
  assert.doesNotMatch(inside(file, "presentation.toml"), /^title = /m);
  await page.getByText("Click to add a title").waitFor();
  const title = await page.locator("[data-empty-placeholder]").first().boundingBox();
  await page.mouse.click(title.x + title.width / 2, title.y + title.height / 2);
  await page.keyboard.type("Tides and moons");
  await page.keyboard.press("Control+s");
  await until(() => /^title = "Tides and moons"/m.test(inside(file, "presentation.toml")), "the talk to be called so");
  assert.match(inside(file, "presentation.toml"), /^text = "Tides and moons"/m);
  await page.close();
});

test("the empty title of a new presentation says what to do with the caret in it, until something is typed", async () => {
  // On a slow machine, and on one that is not: the caret comes later, or at once.
  for (const by of [0, 250]) {
    const page = await rig.startScreen(1, (page) => (by ? lateMessages(page, "", by) : null));
    const folder = join(await mkdtemp(join(tmpdir(), "decker-stage-new-")), "tides");
    page.once("dialog", (dialog) => dialog.accept(folder));
    await page.locator("[aria-keyshortcuts='Ctrl+N']").waitFor();
    await page.keyboard.press("Control+n");
    await page.locator("[data-caret]").waitFor({ state: "attached" });
    await page.waitForTimeout(by * 4);
    const says = page.getByText("Click to add a title");
    assert.equal(await says.isVisible(), true, `answers ${by} ms late`);
    await page.keyboard.type("Tides");
    await says.waitFor({ state: "detached" });
    await page.close();
  }
});

test("a presentation kept as a file is saved as a folder and back", async () => {
  const { page } = await rig.open(1, latePages);
  const place = await mkdtemp(join(tmpdir(), "decker-stage-convert-"));
  const folder = join(place, "Café folder");
  // From now on, each frame: the canvas never goes without its slide.
  const slides = await status(page, "slides");
  await page.evaluate((slides) => {
    window.missing = [];
    const look = () => {
      const now = document.querySelector("[data-status=slides]")?.textContent.trim();
      if (now !== slides || !document.querySelector(".sheet img")) window.missing.push(now);
      requestAnimationFrame(look);
    };
    look();
  }, slides);
  page.once("dialog", (dialog) => dialog.accept(folder));
  await menu(page, "File", "saveAsFolder");
  await until(() => stat(join(folder, "presentation.toml")).then(() => true, () => false), "the folder to be written");
  // The window goes on with the copy.
  await until(async () => (await page.title()).includes("Café folder"), "the copy to be open");
  await page.waitForTimeout(900);
  assert.deepEqual(await page.evaluate(() => window.missing), [], "the slides stay on the screen");
  const typed = join(place, "Café");
  page.once("dialog", (dialog) => dialog.accept(typed));
  await menu(page, "File", "saveAs");
  await until(async () => (await stat(`${typed}.dks`).catch(() => ({ size: 0 }))).size > 0, "the file to be written");
  assert.match(inside(`${typed}.dks`, "presentation.toml"), /title = /);
  await page.close();
});

/** Has the pages of the slides come a second after the rest, as in a talk of many slides just imported. */
const pagesLast = (page) => page.addInitScript(() => {
  const own = Object.getOwnPropertyDescriptor(WebSocket.prototype, "onmessage");
  Object.defineProperty(WebSocket.prototype, "onmessage", {
    ...own,
    set(hear) {
      own.set.call(this, (message) => {
        if (!message.data.includes('"type":"SlideDelta"')) return hear.call(this, message);
        const without = JSON.parse(message.data, (name, value) => (name === "pages" ? [] : value));
        hear.call(this, new MessageEvent("message", { data: JSON.stringify(without) }));
        setTimeout(() => hear.call(this, message), 1000);
      });
    },
  });
  window.said = [];
  const look = () => {
    const now = document.querySelector("[data-status=laying]")?.textContent.trim();
    if (now && !window.said.includes(now)) window.said.push(now);
    requestAnimationFrame(look);
  };
  look();
});

test("a white slide says that it is being typeset, until it is there", async () => {
  const { page } = await rig.open(1, pagesLast);
  assert.deepEqual(await page.evaluate(() => window.said), ["Typesetting…"], "said while the slide was white");
  await page.locator("[data-status=laying]").waitFor({ state: "detached" });
  await page.close();
});
