// decker Stage from end to end: what can be put in a text of a slide besides letters. A
// formula, a citation and an acronym, with the same gestures as in decker Write.

import assert from "node:assert/strict";
import { readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { slowly } from "../../ui/e2e/fields.mjs";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** Opens the sample at its second slide, the caret at the end of its text. */
async function typingIn() {
  const opened = await rig.open();
  await typeOnSecond(opened.page);
  return opened;
}

/** Opens the sample with places in its ordinary layout, which has none: those of its theme. */
function openWithPlaces() {
  const places = ["title", "body"].map((name) => `[[layouts.placeholders]]\nname = "${name}"\n`).join("\n");
  const ordinary = 'name = "Title and content"\ntheme = "Ocean"\n';
  return rig.open(1, undefined, (text) => text.replace(ordinary, `${ordinary}\n${places}`));
}

/** Shows the second slide and puts the caret at the end of its text. */
async function typeOnSecond(page) {
  await page.locator("[data-slide-item]").nth(1).click();
  const id = await page.locator("[data-slide-item]").nth(1).getAttribute("data-slide-item");
  await page.waitForSelector(`.sheet[data-slide="${id}"] img`);
  await until(async () => (await page.locator("rect.frame[data-element]").count()) > 1, "the elements of the slide");
  const box = await page.locator("rect.frame[data-element]").nth(1).boundingBox();
  await page.mouse.dblclick(box.x + 60, box.y + 20);
  await page.locator("textarea[data-editing]").waitFor({ state: "attached" });
  await page.keyboard.press("Control+End");
}

/** Saves with the keyboard and gives the text of the file. */
async function saved(page, file) {
  const state = page.locator("[data-status=saved]");
  await until(async () => (await state.innerText()) === "Not saved", "the change to be shown");
  await page.keyboard.press("Control+s");
  await until(async () => (await state.innerText()) === "Saved", "the presentation to be saved");
  return readFile(file, "utf8");
}

test("a formula is put in a text of a slide and written in its panel", async () => {
  const { page, file } = await typingIn();
  await page.keyboard.type(" Here ");
  await page.keyboard.press("Control+m");
  const field = page.getByLabel("Typst math");
  await until(async () => await field.evaluate((one) => one === document.activeElement).catch(() => false), "the field of the formula");
  // The notations of the presentation are offered by their first letters.
  await page.keyboard.type("vel");
  await page.getByRole("listbox", { name: "Notations" }).getByRole("option").first().waitFor();
  await page.keyboard.press("Tab");
  await page.keyboard.type(" = d/t");
  await page.keyboard.press("Enter");
  // Enter gives the keyboard back to the text, after the formula.
  await page.keyboard.press("ArrowRight");
  await page.keyboard.type(" and $a^2$ too");
  assert.match(await saved(page, file), /Here \$velocity = d\/t\$ and \$a\^2\$ too/);
  await page.close();
});

test("a formula in a text is displayed, and part of it has a color of the theme", async () => {
  const { page, file } = await typingIn();
  await page.keyboard.type(" Here ");
  await page.keyboard.press("Control+m");
  const field = page.getByLabel("Typst math");
  await until(async () => await field.evaluate((one) => one === document.activeElement).catch(() => false), "the field of the formula");
  await field.fill("sum_i x_i, y");
  // The box is beside its words, not above them.
  const [box, words] = await page.locator("label", { hasText: "Displayed formula" }).evaluate((label) => {
    const range = document.createRange();
    range.selectNodeContents(label);
    return [label.querySelector("input").getBoundingClientRect().toJSON(), [...range.getClientRects()].at(-1).toJSON()];
  });
  assert.ok(words.left > box.right && Math.abs((box.top + box.bottom - words.top - words.bottom) / 2) < 6, JSON.stringify([box, words]));
  await page.getByLabel("Displayed formula").check();
  assert.equal(await field.inputValue(), "display(sum_i x_i\\, y)");
  // The part selected in the field takes the color.
  await field.evaluate((one) => one.setSelectionRange(14, 17));
  const color = page.getByRole("group", { name: "Formula color" });
  await color.locator("[data-role=accent]").click();
  assert.equal(await field.inputValue(), "display(sum_i text(fill: #theme.accent, x_i)\\, y)");
  assert.match(await saved(page, file), /display\(sum_i text\(fill: #theme\.accent, x_i\)/);
  assert.equal(await page.locator(".problems .error, [data-problem=Error]").count(), 0, "the formula is typeset");
  await field.evaluate((one) => one.setSelectionRange(42, 42));
  await page.getByRole("button", { name: "Remove color" }).click();
  await page.getByLabel("Displayed formula").uncheck();
  assert.equal(await field.inputValue(), "sum_i x_i, y");
  assert.match(await saved(page, file), /\$sum_i x_i, y\$/);
  await page.close();
});

test("a notation with a prefix is completed after its dot and printed on the slide", async () => {
  // The notations are read when the presentation opens: they are there before the page.
  const { page, folder } = await rig.open();
  await page.close();
  const notations = join(folder, "notations.toml");
  await writeFile(notations, `${await readFile(notations, "utf8")}\n[notations.layer.thickness]\nsymbol = 'delta'\n`);
  const again = await rig.openAt(folder);
  await typeOnSecond(again);
  await again.keyboard.type(" Here ");
  await again.keyboard.press("Control+m");
  const field = again.getByLabel("Typst math");
  await until(async () => await field.evaluate((one) => one === document.activeElement).catch(() => false), "the field of the formula");
  await again.keyboard.type("layer.th");
  await again.getByRole("listbox", { name: "Notations" }).getByRole("option").first().waitFor();
  await again.keyboard.press("Tab");
  assert.equal(await field.inputValue(), "layer.thickness");
  await again.keyboard.press("Enter");
  assert.match(await saved(again, join(folder, "presentation.toml")), /Here \$layer\.thickness\$/);
  // The problems open by themselves when Typst refuses a formula.
  assert.equal(await again.locator(".problems .error, [data-problem=Error]").count(), 0, "the formula is typeset");
  await again.close();
});

test("an at sign in a text of a slide offers entries and acronyms", async () => {
  const { page, file } = await typingIn();
  await page.keyboard.type(" @knu");
  const offers = page.getByRole("listbox", { name: "Citations and cross-references" }).getByRole("option");
  await until(async () => (await offers.count()) === 1, "the entry to be offered");
  const [list, window] = [await page.getByRole("listbox", { name: "Citations and cross-references" }).boundingBox(), page.viewportSize()];
  assert.ok(list.x + list.width <= window.width && list.y + list.height <= window.height, "the whole list shows");
  await page.keyboard.press("Enter");
  // The Insert menu starts the same.
  await page.keyboard.type(" ");
  await page.keyboard.press("Control+Shift+R");
  await page.keyboard.type("cf");
  await until(async () => (await offers.count()) === 1, "the acronym to be offered");
  await page.keyboard.press("Tab");
  const text = await saved(page, file);
  assert.match(text, /@knuth1984/);
  assert.match(text, /@cfd/);
  await page.close();
});

test("the summary of an entry shows while choosing what to cite, and beside its citation", async () => {
  const { page: first, folder } = await rig.open();
  await first.close();
  const bib = join(folder, "references.bib");
  const text = await readFile(bib, "utf8");
  await writeFile(bib, text.replace("year = 1984", "year = 1984,\n  comment = {The *program*, line by line, with $x^2$.}"));
  const page = await rig.openAt(folder);
  await typeOnSecond(page);

  await page.keyboard.type(" @knu");
  const list = page.getByRole("listbox", { name: "Citations and cross-references" });
  await list.locator("[data-summary]").waitFor();
  assert.match(await list.locator("[data-summary]").innerText(), /^The program, line by line, with/);
  await page.keyboard.press("Enter");
  await until(async () => (await list.count()) === 0, "the offers to close");
  await page.keyboard.press("Shift+ArrowLeft");
  const about = page.locator("[data-pane=inspector]").getByRole("region", { name: "Library summary" });
  await about.getByText("line by line").waitFor();
  // The formula in it is drawn.
  await about.locator("img, svg").first().waitFor();
  await page.close();
});

test("the entries of a .bib file are added to a presentation and cited", async () => {
  const { page, file, folder } = await typingIn();
  await page.locator("[data-bib-file]").setInputFiles({
    name: "mine.bib",
    mimeType: "text/plain",
    buffer: Buffer.from("@article{airy1841, title = {Tides and waves}, author = {George Airy}, year = 1841}\n@book{knuth1984, title = {The TeXbook}, author = {Donald E. Knuth}, year = 1984}\n"),
  });
  // The talk has the second one, whose title it writes `The {\TeX}book`: it is not added twice.
  await page.getByText("1 entry added to the bibliography, 1 already there.").waitFor();
  await page.keyboard.type(" @airy");
  const offers = page.getByRole("listbox", { name: "Citations and cross-references" }).getByRole("option");
  await until(async () => (await offers.count()) === 1, "the entry to be offered");
  await page.keyboard.press("Enter");
  assert.match(await saved(page, file), /@airy1841/);
  assert.match(await readFile(`${folder}/references.bib`, "utf8"), /Tides and waves/);
  await page.close();
});

test("a formula on the slide is written in its field as soon as it is there", async () => {
  const { page, file } = await rig.open();
  await page.locator("rect.frame[data-element]").first().waitFor({ state: "attached" });
  await page.keyboard.press("Control+m");
  await until(() => page.evaluate(() => document.activeElement?.tagName === "TEXTAREA" && document.activeElement.value === "E = m c^2"), "the field of the formula");
  await page.keyboard.type("a = b/c");
  await page.keyboard.press("Enter");
  assert.match(await saved(page, file), /a = b\/c/);
  // Its words for a screen reader are shown, and others can take their place.
  const words = page.getByLabel("Alt text", { exact: true });
  await until(async () => (await words.getAttribute("placeholder")) === "a equals b over c", "the words of the formula");
  await words.fill("a is a ratio");
  await page.keyboard.press("Tab");
  assert.match(await saved(page, file), /alt = "a is a ratio"/);
  await page.close();
});

test("what is typed right after a double click goes in the text", async () => {
  const { page, file } = await rig.open();
  const frame = page.locator("rect.frame[data-element]").first();
  await frame.waitFor({ state: "attached" });
  const box = await frame.boundingBox();
  await page.mouse.dblclick(box.x + box.width / 2, box.y + box.height / 2);
  await page.keyboard.press("End");
  await page.keyboard.type(" at once");
  // The formula goes in the text too, though the window may not know yet that one is typed.
  assert.match(await saved(page, file), / at once/);
  await page.close();
});

test("a new slide takes the layout of an ordinary slide, says what to do, and is typed in at once", async () => {
  const { page, file } = await openWithPlaces();
  // The first slide of the sample is its title slide.
  await page.locator("[data-slide-item]").first().click();
  await page.locator("rect.frame[data-element]").first().waitFor({ state: "attached" });
  await page.keyboard.press("Control+Shift+N");
  // The caret is in the title: nothing to click.
  await page.keyboard.type("Why waves");
  await page.getByText("Click to add text").waitFor();
  assert.equal(await page.getByText("Click to add a title").count(), 0);
  // One click in the empty text types there.
  const box = await page.locator("[data-empty-placeholder]").boundingBox();
  await page.mouse.click(box.x + box.width / 2, box.y + 20);
  await page.keyboard.type("They carry energy");
  const text = await saved(page, file);
  assert.match(text, /Why waves/);
  assert.match(text, /They carry energy/);
  await page.close();
});

test("a formula typed in the notes is a formula, and the notes stay editable where they are", async () => {
  const { page, file } = await rig.open();
  await page.locator("[data-slide-item]").first().click();
  const notes = page.locator("textarea[data-notes]");
  await until(async () => (await notes.inputValue()).startsWith("Start"), "the notes of the slide");
  await notes.click();
  await page.keyboard.press("Control+End");
  await page.keyboard.type(" Say that $E = m c^2$ first.");
  // Saved with one sentence a line, as everywhere.
  assert.match(await saved(page, file), /notes = """\nStart with the photograph\.\nSay that \$E = m c\^2\$ first\."""/);
  // Still written as it was typed, and still open to the keyboard.
  assert.equal(await notes.inputValue(), "Start with the photograph. Say that $E = m c^2$ first.");
  await page.close();
});

test("a new slide is asked for from the notes, and its title takes what is typed next", async () => {
  const { page, file } = await openWithPlaces();
  await page.locator("[data-slide-item]").nth(1).click();
  const count = await page.locator("[data-slide-item]").count();
  const notes = page.locator("textarea[data-notes]");
  await notes.click();
  await page.keyboard.press("Control+End");
  await page.keyboard.type(" Then wait.");
  await page.keyboard.press("Control+Shift+N");
  await page.keyboard.type("After the notes");
  await until(async () => (await page.locator("[data-slide-item]").count()) === count + 1, "the new slide");
  // Nothing of the title went in the notes, which were kept with their slide.
  assert.equal(await notes.inputValue(), "");
  const text = await saved(page, file);
  assert.match(text, /Then wait\./);
  assert.match(text, /After the notes/);
  assert.doesNotMatch(text, /wait\. ?After/);
  await page.close();
});

test("a citation asked for in the menu and given up leaves nothing on the slide", async () => {
  const { page, file } = await typingIn();
  await page.keyboard.type(" one");
  await page.keyboard.press("Control+Shift+R");
  await page.locator(".offers, [role=status]").first().waitFor();
  await page.keyboard.press("Escape");
  await page.keyboard.type(" two");
  assert.match(await saved(page, file), / one two/);
  await page.close();
});

test("a letter typed on the canvas starts the title, Tab goes to the next place, F4 to the properties", async () => {
  const { page, file } = await rig.open();
  await page.locator(".sheet img").first().waitFor();
  await until(async () => (await page.locator("rect.frame[data-element]").count()) > 0, "the elements of the slide");
  await page.keyboard.type("Zq");
  await page.locator("textarea[data-editing]").waitFor({ state: "attached" });
  await page.keyboard.press("F4");
  const pane = () => page.evaluate(() => document.activeElement?.closest("[data-pane]")?.dataset.pane ?? "");
  await until(async () => (await pane()) === "inspector", "the keyboard in the properties");
  await page.keyboard.press("Escape");
  await until(async () => (await pane()) === "text", "the keyboard back on the slide");
  assert.match(await saved(page, file), /Zq/);
  await page.close();
});

test("F4 always goes to a control of the panel and back, whatever is chosen, and the text goes on where it was", async () => {
  const { page, file } = await rig.open();
  await page.locator(".sheet img").first().waitFor();
  await until(async () => (await page.locator("rect.frame[data-element]").count()) > 1, "the elements of the slide");
  const at = () =>
    page.evaluate(() => {
      const here = document.activeElement;
      const pane = here?.closest("[data-pane]")?.dataset.pane;
      return `${pane} ${here?.matches("button, input, select, textarea, [contenteditable=true]") && !here.matches(".field")}`;
    });
  // Nothing on the slide is chosen, then all of it, then one element, then its text has the caret.
  for (const keys of [["Escape", "Escape"], ["Control+a"], ["Escape", "Tab"], ["Enter", "Control+End"]]) {
    for (const key of keys) await page.keyboard.press(key);
    await page.keyboard.press("F4");
    await until(async () => (await at()) === "inspector true", `a control of the panel after ${keys.join(", ")}`);
    await page.keyboard.press("F4");
    await until(async () => (await at()) === "text false", `the slide again after ${keys.join(", ")}`);
  }
  await page.keyboard.type(" Kwfour");
  assert.match(await saved(page, file), / Kwfour/);
  await page.close();
});

test("letters of a slide are raised, linked and highlighted with the keys of a document", async () => {
  const { page, file } = await typingIn();
  await page.keyboard.type(" end");
  for (let letter = 0; letter < 3; letter += 1) await page.keyboard.press("Shift+ArrowLeft");
  await page.keyboard.press("Control+Shift+H");
  await page.keyboard.press("Control+k");
  await page.getByRole("textbox", { name: "Link" }).or(page.locator(".bar input")).first().waitFor();
  await page.keyboard.type("example.org");
  await page.keyboard.press("Enter");
  const text = await saved(page, file);
  assert.match(text, /https:\/\/example\.org/);
  assert.match(text, /end/);
  await page.close();
});

test("PageDown goes to the next slide, and what is selected appears at the next click from the menu", async () => {
  const { page, file } = await rig.open();
  const shown = () => page.locator("footer, .status").first().innerText();
  // The presentation of the tests has builds of its own.
  const hidden = (text) => text.split("opacity = 0").length - 1;
  const already = hidden(await readFile(file, "utf8"));
  await until(async () => /Slide 1 of/.test(await shown()), "the first slide");
  await page.keyboard.press("PageDown");
  await until(async () => /Slide 2 of/.test(await shown()), "the second slide");
  // With nothing selected the arrows do the same.
  await page.keyboard.press("ArrowUp");
  await until(async () => /Slide 1 of/.test(await shown()), "the first slide again");
  await page.keyboard.press("Tab");
  await page.locator("[data-element-panel]").waitFor();
  await page.getByRole("menuitem", { name: "Arrange", exact: true }).click();
  await page.locator("[data-menu-command=appearNext]").click();
  await page.locator("[data-builds] [data-step]").waitFor();
  assert.equal(hidden(await saved(page, file)), already + 1);
  // One undo takes both the hiding and the showing back.
  await page.keyboard.press("Control+z");
  await page.locator("[data-builds] [data-step]").waitFor({ state: "detached" });
  assert.equal(hidden(await saved(page, file)), already);
  await page.close();
});

test("bold pressed at a caret in a text box is for the letters typed next, and the button shows it on", async () => {
  const { page, file } = await rig.open(1, slowly);
  await typeOnSecond(page);
  await page.keyboard.type(" It is ");
  await page.keyboard.press("Control+b");
  await page.keyboard.type("deep");
  await page.keyboard.press("Control+b");
  await page.keyboard.type(" and ");
  await page.keyboard.press("Control+i");
  await page.keyboard.type("cold");
  const on = async () => (await page.locator("[data-command=italic]").getAttribute("aria-pressed")) === "true";
  await until(on, "italic to be on");
  // Left and come back to: it is what the letters there are, and bold set and left is forgotten.
  await page.keyboard.press("Control+i");
  await page.keyboard.type(" now");
  await page.keyboard.press("Control+b");
  await page.keyboard.press("ArrowLeft");
  await page.keyboard.press("ArrowRight");
  await page.keyboard.type(".");
  assert.match(await saved(page, file), /It is \*\*deep\*\* and \*cold\* now\./);
  await page.close();
});

test("bold is taken back from the words of a chosen element by the same key", async () => {
  const { page, file } = await typingIn();
  await page.keyboard.type(" Deep");
  await page.keyboard.press("Escape");
  await page.keyboard.press("Control+b");
  assert.match(await saved(page, file), /\*\*[^*]*Deep\*\*/);
  await page.keyboard.press("Control+b");
  assert.doesNotMatch(await saved(page, file), /\*\*[^*]*Deep/);
  await page.close();
});

test("lines pasted in a text stay paragraphs, and a list of a web page stays a list", async () => {
  const { page, file } = await rig.open();
  await typeOnSecond(page);
  await page.evaluate(() => navigator.clipboard.writeText("One\nTwo\nThree"));
  await page.keyboard.press("Enter");
  await saved(page, file);
  await page.keyboard.press("Control+v");
  const lines = await saved(page, file);
  for (const line of ["One", "Two", "Three"]) assert.match(lines, new RegExp(`text = "${line}"\\nbullet = 1`));
  await page.evaluate(async () => {
    const html = new Blob(["<ul><li>Site <b>A</b><ul><li>river mouth</li></ul></li></ul><ol><li>Collect</li></ol>"], { type: "text/html" });
    await navigator.clipboard.write([new ClipboardItem({ "text/html": html, "text/plain": new Blob(["Site A river mouth Collect"], { type: "text/plain" }) })]);
  });
  await page.keyboard.press("Enter");
  await saved(page, file);
  await page.keyboard.press("Control+v");
  const text = await saved(page, file);
  for (const line of ['"Site \\*\\*A\\*\\*"\nbullet = 1', '"river mouth"\nbullet = 2']) {
    assert.match(text, new RegExp(`text = ${line}`));
  }
  // As plain text, the same page has no list.
  await page.keyboard.press("Enter");
  await saved(page, file);
  await page.keyboard.press("Control+Shift+v");
  assert.match(await saved(page, file), /text = "Site A river mouth Collect"/);
  await page.close();
});
