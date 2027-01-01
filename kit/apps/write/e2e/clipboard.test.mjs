// decker Write from end to end: the clipboard with other programs. Real clipboard access
// is not available to a test, so the page's own clipboard (which headless Chromium has)
// stands for the system's: a test puts on it what Word or a browser would, and reads
// what decker puts there.

import assert from "node:assert/strict";
import { access, readFile } from "node:fs/promises";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";
import { atEndOfSecondParagraph, save, savedMatching, status, TEXT } from "./steps.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** Puts what another program would on the clipboard: text, HTML, and a small PNG. */
async function put(page, { text, html, png }) {
  await page.evaluate(
    async ({ text, html, png }) => {
      const parts = {};
      if (text !== undefined) parts["text/plain"] = new Blob([text], { type: "text/plain" });
      if (html !== undefined) parts["text/html"] = new Blob([html], { type: "text/html" });
      if (png) {
        const canvas = new OffscreenCanvas(8, 6);
        canvas.getContext("2d").fillRect(0, 0, 8, 6);
        parts["image/png"] = await canvas.convertToBlob({ type: "image/png" });
      }
      await navigator.clipboard.write([new ClipboardItem(parts)]);
    },
    { text, html, png },
  );
}

/** What the clipboard holds: the text and the HTML of its first item. */
function held(page) {
  return page.evaluate(async () => {
    const [item] = await navigator.clipboard.read();
    const read = async (type) => (item.types.includes(type) ? (await item.getType(type)).text() : null);
    return { text: await read("text/plain"), html: await read("text/html") };
  });
}

/** The words of a Word page: a heading, styled words, a link, a list, a table, junk. */
const WORD = `<html xmlns:o="urn:schemas-microsoft-com:office:office"><head><style>p.MsoNormal {margin:0}</style></head><body>
<!--StartFragment--><h2 style='mso-outline-level:2'>Results</h2>
<p class=MsoNormal style='font-size:12.0pt;mso-bidi-font-size:11.0pt'>A <b>bold</b>, <i>italic</i> and <a href="https://example.org/x">linked</a> word.<o:p></o:p></p>
<ul><li>first point</li><li>second point</li></ul>
<table border=1><tr><th>Name</th><th>Value</th></tr><tr><td>depth</td><td>2</td></tr></table>
<script>alert(1)</script><!--EndFragment--></body></html>`;

test("a picture of a web page that the paste leaves out is said", async () => {
  const { page } = await rig.open(TEXT);
  await atEndOfSecondParagraph(page);
  await put(page, { text: "A tank.", html: '<p>A tank. <img src="https://example.org/tank.png" alt="The tank"></p>' });
  await page.keyboard.press("Control+v");
  await page.locator("[data-told]", { hasText: "1 picture was not pasted." }).waitFor();
  await page.close();
});

test("a selection is copied with its HTML beside its source", async () => {
  const { page } = await rig.open(TEXT);
  await page.getByRole("button", { name: "Method", exact: true }).click();
  await page.keyboard.press("Control+a");
  await page.locator(".selected").first().waitFor();
  await page.keyboard.press("Control+c");
  // A read while the copy is being written is refused: it is read again.
  const isCopied = () => held(page).then(({ html }) => html !== null, () => false);
  await until(isCopied, "the copy");
  const { text, html } = await held(page);
  assert.equal(text, "# Introduction\n\nThe first paragraph.\n\n## Method\n\nThe second paragraph.\n");
  assert.equal(
    html,
    "<h1>Introduction</h1><p>The first paragraph.</p><h2>Method</h2><p>The second paragraph.</p>",
  );
  await page.close();
});

test("the HTML of Word or a browser is pasted as headings, styles, lists and tables, in one step", async () => {
  const { page, file } = await rig.open(TEXT);
  await atEndOfSecondParagraph(page);
  await put(page, { text: "Results\nA bold, italic and linked word.", html: WORD });
  await page.keyboard.press("Control+v");
  await until(async () => (await status(page, "words")) !== "8 words", "the paste");
  await save(page);
  const text = await readFile(file, "utf8");
  assert.match(text, /\n## Results\n/);
  assert.match(text, /A \*\*bold\*\*, \*italic\* and \[linked\]\(https:\/\/example\.org\/x\) word\./);
  assert.match(text, /- first point\n- second point/);
  assert.match(text, /\| *Name *\| *Value *\|/);
  assert.doesNotMatch(text, /alert|mso-|<|MsoNormal/);

  // One undo takes it all back.
  await page.keyboard.press("Control+z");
  await until(async () => (await status(page, "words")) === "8 words", "the undo");
  await page.close();
});

test("Mod+Shift+V pastes plain text, and the Markdown paste keeps its own menu entry", async () => {
  const { page, file } = await rig.open(TEXT);
  await atEndOfSecondParagraph(page);
  await page.keyboard.press("Enter");
  await put(page, { text: "plain *words*", html: "<p>rich <b>words</b></p>" });
  await page.keyboard.press("Control+Shift+v");
  await until(async () => (await status(page, "words")) === "10 words", "the plain paste");
  await save(page);
  assert.match(await readFile(file, "utf8"), /The second paragraph\.\n\nplain \\\*words\\\*\n$/);

  // As Markdown the stars are styles.
  await page.keyboard.press("Enter");
  await page.getByRole("menuitem", { name: "Edit", exact: true }).click();
  await page.getByRole("menuitem", { name: "Paste as Markdown" }).click();
  await until(async () => (await status(page, "words")) === "12 words", "the Markdown paste");
  await save(page);
  assert.match(await readFile(file, "utf8"), /\nplain \\\*words\\\*\n\nplain \*words\*\n$/);
  await page.close();
});

test("a picture on the clipboard becomes a figure with its file in the document's folder", async () => {
  const { page, file, folder } = await rig.open(TEXT);
  await atEndOfSecondParagraph(page);
  await put(page, { png: true });
  await page.keyboard.press("Control+v");
  await until(async () => (await readFile(file, "utf8")).length > 0 && (await page.locator(".sheet img").count()) > 0, "the page");
  await until(
    () => access(join(folder, "figures", "pasted.png")).then(() => true, () => false),
    "the picture to be stored",
  );
  await save(page);
  assert.match(await readFile(file, "utf8"), /!\[[^\]]*\]\(figures\/pasted\.png\)/);
  await page.close();
});

test("cells copied from a spreadsheet are written over the cells of a table, which grows", async () => {
  const table = "# Data\n\n| a | b |\n|---|---|\n| c | d |\n";
  const { page, file } = await rig.open(table);
  await page.getByRole("button", { name: "Data", exact: true }).click();
  await page.keyboard.press("End");
  await page.keyboard.press("ArrowDown");
  // The arrow goes down into the table, to its second cell.
  await put(page, { text: "1\t2\t3\n4\t5\t6\n7\t8\t9\n" });
  await page.keyboard.press("Control+v");
  await until(async () => (await status(page, "saved")) === "Not saved", "the paste");
  await save(page);
  // The caret was in the second cell of the first row: the cells start there, and the table
  // grew a column and a row to hold them.
  const grown = /\| a \| 1 \| 2 \| 3 \|\n\| --- \| --- \| --- \| --- \|\n\| c \| 4 \| 5 \| 6 \|\n\|  \| 7 \| 8 \| 9 \|\n/;
  assert.match(await readFile(file, "utf8"), grown);

  // One undo takes the cells and the rows and columns they made back.
  await page.keyboard.press("Control+z");
  await until(async () => (await status(page, "saved")) === "Not saved", "the undo");
  await save(page);
  assert.match(await readFile(file, "utf8"), /\| a \| b \|\n\| --- \| --- \|\n\| c \| d \|\n/);
  await page.close();
});

test("BibTeX is cited, LaTeX is a formula and columns are a table when pasted in the text", async () => {
  const { page, file, folder } = await rig.open(TEXT);
  await atEndOfSecondParagraph(page);
  await put(page, { text: "@article{airy1841,\n  author = {Airy, G. B.},\n  title = {Tides and Waves},\n  year = {1841}\n}" });
  await page.keyboard.press("Control+v");
  await page.getByText("1 entry added to the bibliography").waitFor();
  await until(async () => (await readFile(join(folder, "references.bib"), "utf8").catch(() => "")).includes("airy1841"), "the work in the file");
  await put(page, { text: "\\begin{equation} P = \\frac{\\rho g}{2} \\end{equation}" });
  await page.keyboard.press("Control+v");
  await until(async () => (await page.locator(".selected").count()) > 0, "the equation");
  await put(page, { text: "Depth\tSpeed\n1\t2\n" });
  await page.keyboard.press("Control+v");
  await until(async () => (await status(page, "words")) !== "8 words", "the table");
  await save(page);
  const text = await readFile(file, "utf8");
  assert.match(text, /The second paragraph\. ?@airy1841|The second paragraph\.\[@airy1841\]/);
  assert.match(text, /\$\$ P = \(rho g\)\/2 \$\$/);
  assert.match(text, /\| *Depth *\| *Speed *\|/);
  await page.close();
});

test("a bibliography and a picture dropped on a page go into the document", async () => {
  const { page, file, folder } = await rig.open(TEXT);
  await atEndOfSecondParagraph(page);
  await page.locator(".sheet").first().evaluate((sheet) => {
    const transfer = new DataTransfer();
    transfer.items.add(new File(["@book{lamb1932,\n  title = {Hydrodynamics},\n  author = {Lamb, H.},\n  year = {1932}\n}\n"], "library.bib"));
    transfer.items.add(new File(['<svg xmlns="http://www.w3.org/2000/svg" width="80" height="40"/>'], "tank.svg", { type: "image/svg+xml" }));
    const box = sheet.getBoundingClientRect();
    const init = { dataTransfer: transfer, bubbles: true, cancelable: true, clientX: box.left + 200, clientY: box.top + 160 };
    sheet.dispatchEvent(new DragEvent("drop", init));
  });
  await page.getByText("1 entry added to the bibliography").waitFor();
  await until(() => access(join(folder, "figures", "tank.svg")).then(() => true, () => false), "the picture to be stored");
  await until(async () => (await page.locator(".selected, .caption-here").count()) > 0, "the figure");
  await save(page);
  assert.match(await readFile(file, "utf8"), /\]\(figures\/tank\.svg\)/);
  assert.match(await readFile(join(folder, "references.bib"), "utf8"), /lamb1932/);
  await page.close();
});

test("a clipboard that changes as it is read is read again, and one that refuses a cut leaves the words", async () => {
  const { page, file } = await rig.open(TEXT);
  await atEndOfSecondParagraph(page);
  await page.evaluate(async () => {
    await navigator.clipboard.writeText("Pasted.");
    // Something else is copied between the list of what there is and the first content asked for.
    const [own, taken] = [ClipboardItem.prototype.getType, new DOMException("Clipboard data has changed", "InvalidStateError")];
    ClipboardItem.prototype.getType = function () {
      ClipboardItem.prototype.getType = own;
      return Promise.reject(taken);
    };
  });
  await page.keyboard.press("Control+v");
  await savedMatching(page, file, /The second paragraph\.Pasted\./);
  await page.evaluate(() => (navigator.clipboard.write = () => Promise.reject(new DOMException("held", "NotAllowedError"))));
  await page.keyboard.press("Control+Shift+ArrowLeft");
  await page.keyboard.press("Control+x");
  await page.getByText("Nothing copied").waitFor();
  await page.keyboard.press("End");
  await page.keyboard.type(" Kept.");
  await savedMatching(page, file, /The second paragraph\.Pasted\.\sKept\./);
  await page.close();
});
