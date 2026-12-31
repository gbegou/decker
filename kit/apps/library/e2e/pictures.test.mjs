// The pictures of decker Library: found, changed, added, and put in the document that is open in decker Write.

import assert from "node:assert/strict";
import { readdir, readFile } from "node:fs/promises";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { weakOf } from "../../looks/contrast.mjs";
import { badOf } from "../../looks/measure.mjs";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

const svg = (color) => `<svg xmlns="http://www.w3.org/2000/svg" width="80" height="40"><rect width="80" height="40" fill="${color}"/></svg>`;
const PICTURES = `[[pictures]]
file = "tank.svg"
caption = "The wave tank"
credit = "Ana Le Gall"
license = "CC BY 4.0"
alt = "A long glass tank"
keywords = ["tank", "waves"]

[[pictures]]
file = "sea.svg"
caption = "A rough sea"
keywords = ["waves"]

[[pictures]]
file = "lost.svg"
caption = "A lost one"
`;

const open = () => rig.open(PICTURES, { kind: "Pictures", files: { "tank.svg": svg("teal"), "sea.svg": svg("navy") } });
const card = (page, name) => page.getByRole("option", { name });
const button = (page, name) => page.getByRole("button", { name, exact: true });

test("pictures are shown small, found by their words and keywords, and what is typed is saved and undone", async () => {
  const { page, file } = await open();
  await until(async () => (await page.locator(".cards [role=option]").count()) === 3, "the three pictures");
  await until(async () => (await page.locator("[role=option] img").count()) === 2, "the small pictures");
  assert.ok(await page.locator("[role=option] img").first().evaluate((one) => one.naturalWidth > 100), "drawn");
  await card(page, "A lost one").getByText("File not found").waitFor();

  await page.getByRole("searchbox").fill("gall");
  await until(async () => (await page.locator(".cards [role=option]").count()) === 1, "the one with the credit");
  await page.getByRole("searchbox").fill("");
  await page.getByRole("group", { name: "Filter by keyword" }).getByRole("button", { name: /^waves/ }).click();
  await until(async () => (await page.locator(".cards [role=option]").count()) === 2, "those with the keyword");

  await card(page, "A rough sea").click();
  const detail = page.getByRole("article", { name: "sea.svg" });
  await detail.getByLabel("Credit").fill("Ben Gallois");
  await detail.getByLabel("Credit").press("Tab");
  await until(async () => (await readFile(file, "utf8")).includes('credit = "Ben Gallois"'), "the credit in the file");
  await card(page, "A rough sea").getByText("Ben Gallois").waitFor();
  assert.deepEqual([...(await badOf(page)).filter((one) => /^(cut|out of its button)/.test(one)), ...(await weakOf(page))], []);
  await button(page, "Undo").click();
  await until(async () => !(await readFile(file, "utf8")).includes("Ben Gallois"), "undone");

  await button(page, "Remove from library").click();
  await page.getByText("Removed. The file is still in the folder.").waitFor();
  assert.ok(!(await readFile(file, "utf8")).includes("sea.svg"));
  await page.close();
});

test("the arrows go through the pictures by lines, and Delete takes one out", async () => {
  const { page, file } = await open();
  await page.getByRole("searchbox").press("ArrowDown");
  const at = () => page.locator("[role=option][aria-selected=true]").getAttribute("data-entry");
  await until(async () => (await at()) === "lost.svg", "the first of them, the last added");
  await page.keyboard.press("ArrowRight");
  await until(async () => (await at()) === "sea.svg", "the one beside it");
  await page.keyboard.press("End");
  await until(async () => (await at()) === "tank.svg", "the last");
  await page.keyboard.press("Delete");
  await until(async () => !(await readFile(file, "utf8")).includes("tank.svg"), "taken out");
  await page.close();
});

test("pictures dropped on the window are copied once, in one step", async () => {
  const { page, folder, file } = await open();
  await page.evaluate((given) => {
    const files = new DataTransfer();
    for (const [name, text] of given) files.items.add(new File([text], name, { type: "image/svg+xml" }));
    window.dispatchEvent(new DragEvent("drop", { dataTransfer: files, bubbles: true, cancelable: true }));
  }, [["again.svg", svg("teal")], ["tank.svg", svg("red")], ["new.svg", svg("lime")]]);
  await page.getByText("2 added, 1 already in library").waitFor();
  assert.deepEqual((await readdir(folder)).sort(), ["new.svg", "pictures.toml", "sea.svg", "tank-2.svg", "tank.svg"]);
  await button(page, "Undo").click();
  await until(async () => !/tank-2|new\.svg/.test(await readFile(file, "utf8")), "both taken back in one step");
  await page.close();
});

test("a picture goes to the document that is open, with its caption and credit, and comes back changed only when asked", async () => {
  const { page: paper, folder } = await rig.document("A first paragraph.\n");
  const { page, file } = await open();
  await page.getByText("Use as my library").click();
  await page.getByText("My library", { exact: true }).waitFor();
  await paper.locator(".sheet img").first().click({ position: { x: 300, y: 200 } });
  await paper.keyboard.press("Control+End");
  await card(page, "The wave tank").click();
  await button(page, "Insert").click();
  // CC BY asks for the name of the author: it is printed, and the window says so.
  await page.getByText(/^Inserted in .*Its credit shows too, because its license asks for one\.$/).waitFor();
  const written = () => readFile(join(folder, "document.md"), "utf8");
  await until(async () => {
    await paper.keyboard.press("Control+s");
    return (await written()).includes("figures/tank.svg");
  }, "the figure");
  const text = await written();
  assert.match(text, /credit = "Ana Le Gall"\nlicense = "CC BY 4\.0"/);
  assert.match(text, /The wave tank\]?.*figures\/tank\.svg/);
  assert.match(text, /credit="under"/);
  assert.equal(await readFile(join(folder, "figures/tank.svg"), "utf8"), svg("teal"));

  // The list says that the document has it.
  await card(page, "The wave tank").getByText("In document").waitFor();
  assert.equal(await page.getByText("In document").count(), 1);

  // The caret is in the caption of the new figure: its panel is shown.
  await paper.bringToFront();
  await paper.keyboard.press("F4");
  const known = paper.locator("[data-picture-credit]");
  await known.getByText("In library", { exact: true }).waitFor();

  // A caption changed in the library is offered here, and changes nothing until the person takes it.
  const detail = page.getByRole("article", { name: "tank.svg" });
  await detail.getByLabel("Picture caption").fill("The long wave tank");
  await detail.getByLabel("Picture caption").press("Tab");
  await known.getByText("Your library says: The long wave tank").waitFor();
  const saved = async () => {
    await paper.keyboard.press("Control+s");
    return written();
  };
  assert.ok(!(await saved()).includes("long wave tank"));
  await button(known, "Use library version").click();
  await until(async () => (await saved()).match(/The long wave tank/g)?.length === 2, "the caption of the picture and of its figure");
  await known.getByText("In library", { exact: true }).waitFor();
  assert.equal(await button(known, "Use library version").count(), 0);

  await known.locator("[data-picture-field=author]").fill("Ben Gallois");
  await button(known, "Send to library").click();
  await known.getByText("The library says something else: Credit. Replace it?").waitFor();
  assert.ok((await readFile(file, "utf8")).includes("Ana Le Gall"));
  await button(known, "Keep library version").click();
  await button(known, "Send to library").waitFor();
  assert.ok((await readFile(file, "utf8")).includes("Ana Le Gall"));
  await paper.close();
  await page.close();
});

test("a caption typed under a figure goes to the library with its picture", async () => {
  const { page, file } = await rig.open("", { kind: "Pictures" });
  await page.getByText("Use as my library").click();
  await page.getByText("My library", { exact: true }).waitFor();
  const { page: paper } = await rig.document("![The new tank](new.svg)\n", { "new.svg": svg("lime") });
  await paper.locator(".sheet img").first().waitFor();
  await paper.keyboard.press("Control+End");
  await paper.keyboard.press("F4");
  const known = paper.locator("[data-picture-credit]");
  await button(known, "Send to library").click();
  await known.getByText("Sent to library").waitFor();
  assert.match(await readFile(file, "utf8"), /file = "new\.svg"\ncaption = "The new tank"/);
  await paper.close();
  await page.close();
});
