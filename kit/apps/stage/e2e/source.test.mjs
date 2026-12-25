// decker Stage from end to end: the Source panel, which shows the file of the presentation or the
// Typst of its export, and follows what is selected.

import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

const slide = (words) => `
[[slides]]

[[slides.elements]]
type = "text"
rect = [100.0, 100.0, 300.0, 100.0]

[[slides.elements.paragraphs]]
text = "${words}"

[[slides.elements]]
type = "shape"
rect = [500.0, 300.0, 100.0, 50.0]
fill = "#aa0000"
`;
const TALK = `title = "Tides"\nwidth = 960.0\nheight = 540.0\n${slide("First words")}${slide("Second words")}`;

const pane = (page) => page.locator("[data-pane=source]");
const marked = async (page) => (await pane(page).locator(".cm-followed").allInnerTexts()).join("\n");

test("the source follows what is selected, in both forms, and leads back to the slide", async () => {
  const { page } = await rig.open(1, undefined, () => TALK);
  await page.locator("rect.frame[data-element]").first().waitFor();
  const middle = async (at) => {
    const box = await page.locator("rect.frame[data-element]").nth(at).boundingBox();
    return [box.x + box.width / 2, box.y + box.height / 2];
  };
  await page.mouse.click(...(await middle(1)), { button: "right" });
  await page.getByRole("menuitem", { name: "Show in source" }).click();
  await until(async () => (await marked(page)).includes('fill = "#aa0000"'), "the shape in the file");
  assert.ok(!(await marked(page)).includes("First words"));

  await pane(page).getByRole("button", { name: "Typst", exact: true }).click();
  await pane(page).getByText("Read-only: decker writes this text from the presentation.").waitFor();
  await until(async () => (await marked(page)).startsWith("#slides.element("), "the shape in the Typst");
  assert.ok((await marked(page)).includes("slides.shape"), await marked(page));

  // A click on the words of the second slide shows it, with the box selected.
  await pane(page).locator(".cm-line", { hasText: "Second words" }).last().click();
  await until(async () => (await marked(page)).includes("Second words"), "the box of the second slide to be marked");
  await page.locator("[data-element-panel]").waitFor();
  await page.locator("[data-slide-item][aria-current=true][aria-label*=\"2\"]").waitFor();
  await page.close();
});
