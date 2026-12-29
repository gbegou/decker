// What is pressed right after a shortcut that opens a box or a field, on a slow machine: it goes there, and
// never in the text behind (`ui/src/document/order.ts`).

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { after, before, test } from "node:test";
import { slowly } from "../../ui/e2e/fields.mjs";
import { lettersLost, noting } from "../../ui/e2e/shortcuts.mjs";
import { start, until } from "./harness.mjs";
import { TEXT, atEndOfSecondParagraph, caretAtRest } from "./steps.mjs";

let rig;
before(async () => (rig = await start()));
after(() => rig?.stop());

const BIB = {
  "references.bib": "@article{smith2020,\n  title = {Waves in a tank},\n  author = {Smith, Ann},\n  year = {2020}\n}\n",
};
/** Selects the last word, "paragraph", from the end of the text: the window has not heard of it when the shortcut comes. */
const WORD = ["ArrowLeft", "Control+Shift+ArrowLeft"];

/** Opens the document on a slow machine and presses keys one right after the other, the caret at the end; `=` starts letters to type, and `copied:` what is in the clipboard. */
async function pressed(...keys) {
  const opened = await rig.open(`+++\nbibliography = ["references.bib"]\n+++\n\n${TEXT}`, BIB, { prepare: slowly });
  const { page } = opened;
  await atEndOfSecondParagraph(page);
  await caretAtRest(page);
  if (keys[0].startsWith("copied:")) await page.evaluate((text) => navigator.clipboard.writeText(text), keys.shift().slice(7));
  for (const key of keys) await (key.startsWith("=") ? page.keyboard.type(key.slice(1)) : page.keyboard.press(key));
  return opened;
}

/** Saves until the text under "Method" is what it must be. */
async function reads({ page, file }, wanted) {
  let last;
  await until(async () => {
    await page.keyboard.press("Control+s");
    await page.waitForTimeout(300);
    last = (await readFile(file, "utf8")).split("## Method")[1].trim();
    return typeof wanted === "string" ? last === wanted : wanted.test(last);
  }, "the text").catch(() => assert.equal(last, wanted));
  await page.close();
}

/** What has the keyboard: its kind, its value and the name of the box it is in. */
const at = (page) =>
  page.evaluate(() => {
    const field = document.activeElement;
    return { tag: field?.tagName, value: field?.value, box: field?.closest("[role=dialog]")?.getAttribute("aria-label") ?? null };
  });

test("Index entry: the entry is typed in its field, and the words of the text stay", async () => {
  await reads(await pressed(...WORD, "Control+Alt+x", "=foam", "Enter", "= z"), 'The second paragraph[]{.index entry="foam"} z.');
});

test("F1: nothing typed goes in the text behind the keyboard shortcuts, and Escape closes them", async () => {
  const opened = await pressed("=q", "F1", "=find", "Enter");
  const box = opened.page.getByRole("dialog", { name: "Keyboard shortcuts" });
  await box.waitFor();
  await until(async () => (await at(opened.page)).box === "Keyboard shortcuts", "the keyboard in the box");
  await opened.page.keyboard.press("Escape");
  await box.waitFor({ state: "detached" });
  await reads(opened, "The second paragraph.q");
  await reads(await pressed("=q", "F1", "=find", "Escape", "=r"), "The second paragraph.qr");
});

test("Link: the address, then Enter, or Tab to the button and Enter", async () => {
  for (const last of [["Enter"], ["Tab", "Enter"]]) {
    await reads(await pressed(...WORD, "Control+k", "=a.org", ...last), "The second [paragraph](https://a.org).");
  }
});

test("Link: an address pasted at once, then Enter", async () => {
  await reads(await pressed("copied:https://b.org", ...WORD, "Control+k", "Control+v", "Enter"), "The second [paragraph](https://b.org).");
});

test("a link that cannot be made drops what was typed for it", async () => {
  await reads(await pressed("=q", "Control+k", "=a.org", "Enter"), "The second paragraph.q");
});

test("Comment: it is sent with Enter, or with Tab and Enter", async () => {
  for (const last of [["Enter"], ["Tab", "Enter"]]) {
    const opened = await pressed(...WORD, "Control+Alt+m", "=Say why.", ...last);
    await opened.page.getByRole("article").filter({ hasText: "Say why." }).waitFor();
    await reads(opened, /^The second \[paragraph\]\{\.comment id="\d+"\}\.$/);
  }
});

test("Formula and equation: Enter and Escape go back to the text, where one goes on", async () => {
  for (const last of ["Enter", "Escape"]) {
    await reads(await pressed("=q ", "Control+m", "=b", last, "= z"), "The second paragraph.q $b$ z");
    await reads(await pressed("Control+Shift+m", "=b", last), "The second paragraph.\n\n$$ b $$");
  }
});

test("PDF: Enter exports", async () => {
  const { page } = await pressed("=q", "Control+Shift+e", "Enter");
  page.on("dialog", (dialog) => void dialog.dismiss());
  await page.getByRole("dialog").waitFor({ state: "detached" });
  await until(async () => (await at(page)).box === null, "the box to close");
  await page.close();
});

test("Settings: Tab goes to the second field, as when one waits", async () => {
  const [slow, fast] = [await pressed("Control+,"), await pressed("Control+,", "Tab")];
  await until(async () => (await at(slow.page)).box !== null, "the settings");
  await slow.page.waitForTimeout(500);
  await slow.page.keyboard.press("Tab");
  const wanted = await at(slow.page);
  await until(async () => JSON.stringify(await at(fast.page)) === JSON.stringify(wanted), "the keyboard in the same place");
  for (const { page } of [slow, fast]) await page.close();
});

test("Citation: Enter takes the work of the list, which comes later, and one goes on", async () => {
  for (const last of ["Enter", "Tab"]) {
    await reads(await pressed("= ", "Control+Shift+r", "=smi", last, "= z"), /^The second paragraph\. \[?@smith2020\]? z$/);
  }
});

test("the palette asked for right after another shortcut has the keys pressed next", async () => {
  await reads(await pressed(...WORD, "Control+b", "Control+Shift+P", "=italic", "Enter"), "The second ***paragraph***.");
});

test("Close: Enter saves, Escape stays, and nothing is typed in the text the question is about", async () => {
  const saved = await pressed("=q", "Control+w", "Enter");
  await saved.page.getByRole("button", { name: "New document…" }).waitFor();
  assert.match(await readFile(saved.file, "utf8"), /The second paragraph\.q\n$/);
  await saved.page.close();
  await reads(await pressed("=q", "Control+w", "=lost", "Escape", "=r"), "The second paragraph.qr");
});

test("Close: what is typed after it goes nowhere when there is nothing to ask", async () => {
  const { page, file } = await pressed("Control+w", "=lost", "Enter");
  await page.getByRole("button", { name: "New document…" }).waitFor();
  assert.doesNotMatch(await readFile(file, "utf8"), /lost/);
  await page.close();
});

test("F7: Enter takes the first suggestion, and is not typed over the word", async () => {
  await reads(await pressed("= teh end", "F7", "Enter"), "The second paragraph. the end");
  // With nothing to correct one goes on in the text.
  await reads(await pressed("=q", "F7", "=r"), "The second paragraph.qr");
});

test("Suggesting changes without a name: the settings ask for it, and have what is typed next", async () => {
  const { page } = await pressed("Control+Shift+t", "=Ann");
  const box = page.getByRole("dialog");
  await box.waitFor();
  await until(async () => (await at(page)).value === "Ann", "the name in its field");
  await page.close();
});

test("letters composed with an input method or a dead key are typed once, in the text and in a box asked for just before", async () => {
  const opened = await pressed("=q");
  const { page } = opened;
  // What Chromium does when the system composes: the letter changes in the field, then it is taken.
  const composer = await page.context().newCDPSession(page);
  const compose = async (...steps) => {
    for (const text of steps) await composer.send("Input.imeSetComposition", { text, selectionStart: text.length, selectionEnd: text.length });
    await composer.send("Input.insertText", { text: steps.at(-1) });
  };
  await compose("´", "é");
  await page.keyboard.type("t");
  await compose("n", "ni", "你");
  await page.keyboard.press("Control+Shift+ArrowLeft");
  await page.keyboard.press("Control+Alt+m");
  await compose("^", "ô");
  await page.keyboard.type("k");
  await page.keyboard.press("Enter");
  await page.getByRole("article").filter({ hasText: /ôk/ }).waitFor();
  await reads(opened, /^The second paragraph\.\[?qét\[?你\]\{\.comment id="\d+"\}$/);
});

test("no shortcut that opens something leaves the letters pressed next in the text", async () => {
  const lost = await lettersLost("write", async () => {
    const { page } = await rig.open(`+++\nbibliography = ["references.bib"]\n+++\n\n${TEXT}`, BIB, { prepare: noting });
    await atEndOfSecondParagraph(page);
    await page.keyboard.type(" teh end");
    await page.keyboard.press("Control+Shift+ArrowLeft");
    await page.waitForTimeout(1500);
    return page;
  });
  assert.deepEqual(lost, []);
});
