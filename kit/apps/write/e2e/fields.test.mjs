// What is typed in the fields of the panels of decker Write is never lost: neither to an answer that
// comes while one types, nor to a save asked with the keyboard still in the field, nor to the next field.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { after, before, test } from "node:test";
import { chosenAtOnce, clickedAfter, lostOf, savedInside, SEEN, slowly, typedMeanwhile, verySlowly } from "../../ui/e2e/fields.mjs";
import { start, until } from "./harness.mjs";
import { menu, unfold } from "./steps.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** The other files of the document. */
const FILES = {
  "tank.svg": '<svg xmlns="http://www.w3.org/2000/svg" width="300" height="120"><rect width="300" height="120" fill="#89a"/></svg>',
  "references.bib":
    "@book{knuth1984, title = {The TeXbook}, author = {Knuth, Donald}, year = {1984}}\n@book{lamport1986, title = {LaTeX}, author = {Lamport, Leslie}, year = {1986}}\n",
};

/** Opens a document with a block under the heading "Method", and selects it, or puts the caret in it. */
async function open(block, keys, prepare) {
  const head = '+++\nbibliography = ["references.bib"]\n+++\n\n';
  const opened = await rig.open(`${head}# Method\n\n${block}\n`, FILES, { prepare });
  const { page } = opened;
  await page.getByRole("button", { name: "Method", exact: true }).click();
  await page.keyboard.press("End");
  for (const key of keys) await page.keyboard.press(key);
  const panel = page.getByRole("region", { name: "Properties" });
  if ((await panel.count()) === 0) {
    await page.keyboard.press("F4");
    // The key is done a moment later, on a slow machine: not while the test types in a field.
    await until(() => page.evaluate(() => Boolean(document.activeElement?.closest("[data-pane=inspector]"))), "the keyboard in the panel");
  }
  return { ...opened, panel };
}

/** Puts the caret in the block under the heading, or selects it; what has no text is selected from its side only. */
const DOWN = ["ArrowDown"];
const RIGHT = ["ArrowRight"];

const CITATION = "[@knuth1984; @lamport1986] here.";
const INDEXED = "Tides[]{.index entry=\"tide\"} here.";
const TABLE = "| a | b |\n|---|---|\n| 1 | 2 |\n\nTable: Numbers.";

/** The fields: the name, the block, the keys to it, how to find it, two values, what the file then says. */
const FIELDS = [
  ["a label", "![A tank.](tank.svg)", DOWN, (panel) => panel.locator("[data-field=label]"), ["fig:one", "fig:two"], /#fig:two/],
  ["an alt text", "![A tank.](tank.svg)", DOWN, (panel) => panel.getByLabel("Alt text", { exact: true }), ["One", "Two"], /alt="?Two/],
  ["a crop", "![A tank.](tank.svg)", DOWN, (panel) => panel.getByLabel("Left", { exact: true }), ["5", "7"], /trim="7 /],
  ["the width of a figure", "![A tank.](tank.svg)", DOWN, (panel) => panel.getByLabel("Width (% of text)"), ["50", "60"], /width="60%"/],
  ["the language of code", "```python\nx = 1\n```", RIGHT, (panel) => panel.getByLabel("Language", { exact: true }), ["rust", "c"], /```c\n/],
  ["code", "```python\nx = 1\n```", RIGHT, (panel) => panel.getByLabel("Code", { exact: true }), ["x = 2", "x = 3"], /\nx = 3\n/],
  ["Typst markup", "```{=typst}\n#circle()\n```", RIGHT, (panel) => panel.getByLabel("Typst markup"), ["#square()", "#line()"], /\n#line\(\)\n/],
  ["the LaTeX for it", "```{=typst}\n#circle()\n```", RIGHT, (panel) => panel.getByLabel("LaTeX replacement"), ["One", "Two"], /Two/],
  ["an equation", "$$ a = b $$", RIGHT, (panel) => panel.getByLabel("Typst math"), ["a = c", "a = d"], /a = d/],
  ["the words of an equation", "$$ a = b $$", RIGHT, (panel) => panel.locator("[data-spoken]"), ["One", "Two"], /alt="?Two/],
  ["the first number of a list", "1. One\n2. Two", DOWN, (panel) => panel.getByLabel("Start at"), ["3", "4"], /^4\. One/m],
  ["the name of a theorem", "::: {.theorem}\nWaves are waves.\n:::", DOWN, (panel) => panel.getByLabel("Name", { exact: true }), ["Airy", "Stokes"], /Stokes/],
  ["the width of a column", TABLE, DOWN, (panel) => panel.getByLabel("Column width (%)"), ["30", "40"], /widths="[^"]*40%/],
  ["the header rows", TABLE, DOWN, (panel) => panel.getByLabel("Header rows"), ["0", "2"], /header="2"/],
];
const wanted = (list) => list.filter(([name]) => !process.env.FIELD || name === process.env.FIELD);

/** The places of a line that have a field: a citation, a mark of the index. */
const IN_LINE = [
  ["the page of a citation", CITATION, (panel) => panel.getByLabel("Locator (knuth1984)"), ["p. 1", "p. 2"], /@knuth1984, p\. 2/, ["Shift+ArrowRight"]],
  ["an entry of the index", INDEXED, (panel) => panel.getByLabel("Entry", { exact: true }), ["wave", "swell"], /entry="?swell/, ["Control+ArrowRight", "Shift+ArrowRight"]],
];

/** Opens a line, with one of its things selected by some keys from its start. */
const openLine = (line, keys, prepare) => open(line, ["ArrowRight", ...keys], prepare);

test("a field of a block keeps what is typed while the answer to the change before arrives", async () => {
  const check = async (block, keys, find, values) => {
    const { page, panel } = await open(block, keys, slowly);
    const field = find(panel);
    await field.waitFor();
    const wrong = await typedMeanwhile(page, field, values);
    await page.close();
    return wrong;
  };
  assert.deepEqual(await lostOf(wanted(FIELDS), check), []);
});

test("a field of a block is saved with the keyboard still in it", async () => {
  const check = async (block, keys, find, [, typed], inFile) => {
    const { page, file, panel } = await open(block, keys);
    const wrong = await savedInside(page, find(panel), typed, async () => inFile.test(await readFile(file, "utf8")));
    await page.close();
    return wrong;
  };
  assert.deepEqual(await lostOf(wanted(FIELDS), check), []);
});

test("a field of a thing in the line keeps what is typed, and is saved with the keyboard still in it", async () => {
  const check = async (line, find, values, inFile, keys) => {
    const slow = await openLine(line, keys, slowly);
    await find(slow.panel).waitFor();
    const lost = await typedMeanwhile(slow.page, find(slow.panel), values);
    await slow.page.close();
    if (lost) return lost;
    const { page, file, panel } = await openLine(line, keys);
    const wrong = await savedInside(page, find(panel), values[1], async () => inFile.test(await readFile(file, "utf8")));
    await page.close();
    return wrong;
  };
  assert.deepEqual(await lostOf(wanted(IN_LINE), check), []);
});

/** The fields of the whole document. */
const WHOLE = [
  ["the title", (panel) => panel.locator('[data-title-part="Title"]'), ["One", "Two"], /^title = "Two"/m],
  ["the name of an author", (panel) => panel.locator("[data-author-name]").first(), ["Ana", "Ana Lopes"], /name = "Ana Lopes"/],
  ["the email of an author", (panel) => panel.getByLabel("Author email"), ["a@b.org", "ana@b.org"], /email = "ana@b\.org"/],
  ["the institutions", (panel) => panel.getByLabel("Institutions"), ["Brest", "Rennes"], /Rennes/],
  ["the abstract", (panel) => panel.locator('[data-title-part="Summary"]'), ["Short.", "Long."], /Long\./],
  ["the keywords", (panel) => panel.locator('[data-title-part="Keywords"]'), ["waves", "waves, tides"], /keywords = \["waves", "tides"\]/],
  ["the date", (panel) => panel.getByLabel("Date", { exact: true }), ["2026", "2027"], /^date = "2027"/m],
  ["a margin", (panel) => panel.locator('[data-field="page.margins.top"]'), ["30mm", "45mm"], /45mm/],
  ["the line spacing", (panel) => panel.locator('[data-field="text.leading"]'), ["0.7", "0.526"], /leading = 0\.526/],
];

/** Opens a document with an author, and the panel of the whole document. */
async function openWhole(prepare) {
  const opened = await rig.open('+++\ntitle = "Waves"\n\n[[authors]]\nname = "Ben Roe"\n+++\n\n# Method\n\nWords.\n', {}, { prepare });
  await menu(opened.page, "View", "toggleDocument");
  const panel = opened.page.getByRole("region", { name: "Document" });
  await panel.locator("[data-author-name]").waitFor();
  return { ...opened, panel };
}

test("the fields of the whole document keep what is typed", async () => {
  const { page, panel } = await openWhole(slowly);
  assert.deepEqual(await lostOf(wanted(WHOLE), (find, values) => typedMeanwhile(page, find(panel), values)), []);
  await page.close();
});

test("the fields of the whole document are saved with the keyboard still in them", async () => {
  const check = async (find, [, typed], inFile) => {
    const { page, file, panel } = await openWhole();
    const wrong = await savedInside(page, find(panel), typed, async () => inFile.test(await readFile(file, "utf8")));
    await page.close();
    return wrong;
  };
  assert.deepEqual(await lostOf(wanted(WHOLE), check), []);
});

test("two fields typed one right after the other both reach the file", async () => {
  /** Types in each field and leaves it at once, then saves and gives the file. */
  const both = async ({ page, file, panel }, list) => {
    for (const [find, value] of list) await find(panel).fill(value);
    await page.keyboard.press("Tab");
    await page.waitForTimeout(2 * SEEN);
    await page.keyboard.press("Control+s");
    await until(async () => (await page.locator("[data-status=saved]").innerText()) === "Saved", "the document to be saved");
    await page.close();
    return readFile(file, "utf8");
  };
  const cited = await openLine(CITATION, ["Shift+ArrowRight"], slowly);
  const pages = [
    [(panel) => panel.getByLabel("Locator (knuth1984)"), "p. 2"],
    [(panel) => panel.getByLabel("Locator (lamport1986)"), "p. 9"],
  ];
  assert.match(await both(cited, pages), /@knuth1984, p\. 2; @lamport1986, p\. 9/);
  const raw = await open("```{=typst}\n#circle()\n```", RIGHT, slowly);
  const text = await both(raw, [
    [(panel) => panel.getByLabel("Typst markup"), "#square()"],
    [(panel) => panel.getByLabel("LaTeX replacement"), "A square."],
  ]);
  assert.match(text, /#square\(\)/);
  assert.match(text, /A square\./);
});

test("the alignment of a column chosen right after its width keeps the width, and going back is a change", async () => {
  const { page, file, panel } = await open(TABLE, DOWN, slowly);
  await panel.getByLabel("Column width (%)").fill("40");
  await page.keyboard.press("Tab");
  const align = panel.getByLabel("Column alignment");
  await chosenAtOnce(align, ["Right", "Center"]);
  await page.waitForTimeout(2 * SEEN);
  await page.keyboard.press("Control+s");
  await until(async () => /widths="[^"]*40%/.test(await readFile(file, "utf8")), "the width in the file");
  assert.match(await readFile(file, "utf8"), /\|\s*:-+:\s*\|/, "the alignment in the file");
  await page.close();
});

test("undo in a field takes back what is typed there; from the menu, the change of the field", async () => {
  const { page, file, panel } = await open('![A tank.](tank.svg){alt="A tank"}', DOWN);
  const field = panel.getByLabel("Alt text", { exact: true });
  await field.focus();
  await page.keyboard.press("End");
  await page.keyboard.type(" at night");
  // The browser takes back what was typed there, some letters at a time.
  await until(async () => {
    await page.keyboard.press("Control+z");
    return (await field.inputValue()) === "A tank";
  }, "the letters to be taken back in the field");
  await field.fill("A tank at night");
  await menu(page, "Edit", "undo");
  await until(async () => (await field.inputValue()) === "A tank", "the alt text of before in the field");
  await menu(page, "Edit", "redo");
  await until(async () => (await field.inputValue()) === "A tank at night", "the alt text again");
  await page.keyboard.press("Control+s");
  await until(async () => /alt="A tank at night"/.test(await readFile(file, "utf8")), "the alt text in the file");
  await page.close();
});

test("a click in a field right after F4 is where the keyboard stays", async () => {
  const { page, panel } = await open("![A tank.](tank.svg)", DOWN, verySlowly);
  const field = panel.getByLabel("Alt text", { exact: true });
  await field.waitFor();
  await page.keyboard.press("Escape");
  await clickedAfter(page, field);
  await page.close();
});

test("F4 keeps the keyboard in the panel when the field it went to is drawn anew", async () => {
  const { page } = await open("Words.", []);
  const held = () => page.evaluate(() => document.activeElement?.closest("[data-pane]")?.dataset.pane ?? "nowhere");
  assert.equal(await held(), "inspector");
  // The panel has it until its first field is there.
  await until(() => page.evaluate(() => document.activeElement?.matches("input, select")), "the keyboard in a field");
  // As the panel does when the answer of the session comes a moment after the key.
  await page.evaluate(() => document.activeElement.replaceWith(document.activeElement.cloneNode(true)));
  await until(async () => (await held()) === "inspector", "the keyboard in the new field");
  await page.close();
});

test("the language of a section is that of its text, up to the next section", async () => {
  const { page, file } = await rig.open('+++\nlanguage = "fr"\n+++\n\n# Method\n\nWords.\n\n# Suite\n\nMots.\n', {});
  const language = (name) => page.getByRole("button", { name: new RegExp(name) }).first().waitFor();
  await page.getByRole("button", { name: "Method", exact: true }).click();
  const panel = page.getByRole("region", { name: "Properties" });
  if ((await panel.count()) === 0) await page.keyboard.press("F4");
  await panel.getByLabel("Section language").selectOption("en-GB");
  await language("English \\(United Kingdom\\)");
  await page.keyboard.press("Control+s");
  await until(async () => (await readFile(file, "utf8")).includes('# Method {section-lang="en-GB"}'), "the language in the file");
  await page.getByRole("button", { name: "Suite", exact: true }).click();
  await language("French");
  await page.close();
});

test("the headers of left-hand pages are asked for only when one prints on two sides, and stay when that is undone", async () => {
  const { page, file } = await rig.open("# Method\n\nWords.\n");
  await page.getByRole("menuitem", { name: "View", exact: true }).click();
  await page.locator("[data-menu-command=toggleDocument]").click();
  const panel = page.getByRole("region", { name: "Document" });
  await unfold(page, "Headers and footers");
  const group = panel.getByRole("group", { name: "Left-hand pages" });
  const left = group.getByLabel("Left", { exact: true });
  await panel.getByLabel("Header left", { exact: true }).waitFor();
  assert.equal(await left.count(), 0);
  assert.equal(await group.count(), 0);
  await panel.getByLabel("Two-sided").check();
  await unfold(page, "Left-hand pages");
  await left.fill("{chapter}");
  await left.press("Tab");
  await panel.getByLabel("Header center", { exact: true }).fill("Draft");
  await panel.getByLabel("Two-sided").uncheck();
  await until(async () => (await left.count()) === 0, "the fields to go");
  // What was typed in the field beside those that went is its own.
  assert.equal(await panel.getByLabel("Header center", { exact: true }).inputValue(), "Draft");
  await page.keyboard.press("Control+s");
  await until(async () => /Draft/.test(await readFile(file, "utf8")), "the header in the file");
  assert.match(await readFile(file, "utf8"), /\{chapter\}/);
  await page.close();
});

test("a cross-reference to an equation is shown as one in its panel, with its number in parentheses", async () => {
  const { page, file } = await rig.open("# Method\n\n@eq:e holds.\n\n$$ a = b $$ {#eq:e}\n");
  await page.getByRole("button", { name: "Method", exact: true }).click();
  await page.keyboard.press("End");
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Shift+ArrowRight");
  await page.keyboard.press("F4");
  const form = page.getByRole("region", { name: "Properties" }).getByLabel("Format");
  await form.waitFor();
  // Each form as it prints there.
  const offered = async () => (await form.locator("option").allInnerTexts()).map((words) => words.replace(/\u00a0/g, " "));
  await until(async () => (await offered())[0] === "Equation (1) (layout)", "the examples");
  assert.ok((await offered()).includes("Eq. (1)"));
  await form.selectOption("Parens");
  await page.keyboard.press("Control+s");
  await until(async () => (await readFile(file, "utf8")).includes("[@eq:e]{.parens} holds."), "the form in the file");
  await page.close();
});

test("Indent after headings shows once the first lines are indented, and keeps its value", async () => {
  const { page, file } = await rig.open("# Method\n\nWords.\n", {}, { prepare: slowly });
  await menu(page, "View", "toggleDocument");
  const panel = page.getByRole("region", { name: "Document" });
  const [indent, after] = [panel.getByLabel("First-line indent"), panel.getByLabel(/^Indent after headings/)];
  await indent.waitFor();
  assert.equal(await after.count(), 0);
  await indent.fill("1em");
  await indent.press("Tab");
  await after.selectOption("always");
  await indent.fill("0pt");
  await indent.press("Tab");
  await until(async () => (await after.count()) === 0, "the field to go");
  await indent.fill("2em");
  await indent.press("Tab");
  await until(async () => (await after.count()) === 1, "the field to come back");
  assert.equal(await after.inputValue(), "always");
  await page.keyboard.press("Control+s");
  await until(async () => /indent_first = "always"/.test(await readFile(file, "utf8")), "the value in the file");
  await page.close();
});

test("the fonts there are for formulas are offered, and one that is not there is said", async () => {
  const { page } = await rig.open('+++\n[layout]\nbase = "US Letter article"\n\n[layout.text]\nmath_font = "Garamond-Math"\n+++\n\n# Method\n\nWords.\n');
  await menu(page, "View", "toggleDocument");
  const panel = page.getByRole("region", { name: "Document" });
  const math = panel.locator('[data-field="text.math_font"]');
  await panel.locator("[data-missing-font]").waitFor();
  assert.equal(await math.inputValue(), "Garamond-Math");
  assert.match(await panel.locator("[data-missing-font]").innerText(), /Font not found/);
  // Those of the computer come after, with where they are.
  const offered = await math.evaluate((field) => [...field.list.options].filter((one) => one.label !== "On this computer").map((one) => one.value));
  assert.deepEqual(offered, ["Fira Math", "New Computer Modern Math"]);
  await math.fill("Fira Math");
  await math.press("Tab");
  await until(async () => (await panel.locator("[data-missing-font]").count()) === 0, "nothing missing");
  await page.close();
});
