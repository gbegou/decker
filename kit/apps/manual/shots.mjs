// Takes every picture of the user manual from the running apps, into
// `docs/manual/src/images/`.
//
//   npm run manual:pictures                  all of them
//   npm run manual:pictures -- write-review  those named (a part of the name is enough)
//
// A picture is an entry of `pictures`: its name, and the steps that bring the app to what is
// shown, made with the mouse and the keyboard as a reader of the manual makes them. When a
// step no longer works, the script stops with the name of the picture: the manual then says
// something the app no longer does, and both are to be looked at.
//
// Pictures are taken at two pixels a point and written with a palette of 256 colors, which
// makes them about three times smaller. The colors are chosen to be near every color there is
// (MAXCOVERAGE), and then set to those most seen (kmeans): the usual way counts pixels only, and
// gave a small thing in a color of its own, such as the ball of a pendulum, a color of the text.

import { execFileSync, spawn } from "node:child_process";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import { start } from "./rig.mjs";

const images = fileURLToPath(new URL("../../../docs/manual/src/images/", import.meta.url));

// ---- What the steps are made of ----

/** Chooses an entry of a menu. */
async function menu(page, title, command) {
  await page.getByRole("menuitem", { name: title, exact: true }).click();
  await page.locator(`[data-menu-command=${command}]`).click();
}

/** Opens a menu and leaves it open. */
const openMenu = (page, title) => page.getByRole("menuitem", { name: title, exact: true }).click();

/** Waits until the pages have caught up with what was typed. */
const settle = (page, time = 900) => page.waitForTimeout(time);

const button = (page, name) => page.getByRole("button", { name, exact: true }).first();

/** Goes to a heading by the outline. */
const goTo = (page, heading) => page.locator("nav button", { hasText: heading }).click();

/** Puts the caret at the end of the last paragraph of the paper. */
async function endOfPaper(page) {
  await goTo(page, "Conclusion");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Control+ArrowDown");
  await page.keyboard.press("End");
  await settle(page, 400);
}

/** Leaves in a document what Receive leaves when Ben changed the same entry and the same title as Ana. */
async function bothChanged(folder) {
  const file = join(folder, "document.md");
  const waits = (id, of, name, theirs, more = "") =>
    `[[differences]]\nid = ${id}\nof = "${of}"\nname = "${name}"\nauthor = "Ben Ito"\n${more}` +
    `date = "2026-12-20T10:00:00Z"\ntheirs = ${JSON.stringify(theirs)}\n`;
  const entry = (await readFile(join(folder, "references.bib"), "utf8")).match(/@article\{nelson1986[^]*?\n\}\n/)[0];
  const theirs = entry.replace("{Nelson, Robert A. and Olsson, M. G.}", "{Nelson, R. A. and Olsson, M. G.}").replace("112--121", "112-121");
  const title = 'title = "How long a pendulum takes at large amplitude"';
  const both = [
    waits(1, "entry", "nelson1986", theirs, 'file = "references.bib"\n'),
    waits(2, "title", "title", title),
  ].join("\n");
  const text = await readFile(file, "utf8");
  await writeFile(file, text.replace("\n+++\n", `\n\n${both}+++\n`));
}

/** Answers the next questions for a path, in order (a browser asks where the desktop app
 * shows the file window of the system). */
function answer(page, ...paths) {
  page.removeAllListeners("dialog");
  page.on("dialog", (dialog) => dialog.accept(paths.shift() ?? dialog.defaultValue()));
}

/** Chooses a menu entry that opens a window of its own (a manager, the talk). */
async function popup(page, act) {
  const [window] = await Promise.all([page.context().waitForEvent("page"), act()]);
  await settle(window, 1500);
  return window;
}

/** Clicks an element of the slide, by its rank from back to front. */
async function clickElement(page, rank, clicks = 1) {
  const box = await page.locator("rect.frame[data-element]").nth(rank).boundingBox();
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2, { clickCount: clicks });
  await settle(page, 400);
}

async function slide(page, number) {
  await page.locator("[data-slide-item]").nth(number - 1).click();
  await settle(page);
}

/** The part of a window that holds what is found, with a margin round it. */
async function around(page, locators, margin = 12) {
  const boxes = [];
  for (const locator of locators) boxes.push(await locator.boundingBox());
  const { width, height } = page.viewportSize();
  const x = Math.max(0, Math.min(...boxes.map((box) => box.x)) - margin);
  const y = Math.max(0, Math.min(...boxes.map((box) => box.y)) - margin);
  const right = Math.min(width, Math.max(...boxes.map((box) => box.x + box.width)) + margin);
  const bottom = Math.min(height, Math.max(...boxes.map((box) => box.y + box.height)) + margin);
  return { x, y, width: right - x, height: bottom - y };
}

/** The picture of a start screen: its card, in a window high enough for the whole of it. */
async function startCard(page) {
  await page.setViewportSize({ width: 1280, height: 1000 });
  await settle(page, 400);
  return { page, clip: await around(page, [page.locator(".card-of-start")], 40) };
}

/** Opens the box "Export as PDF" unless it is open, and gives the picture of the box alone. */
async function pdfBox(page, open = true) {
  if (open) await page.keyboard.press("Control+Shift+E");
  const box = page.locator("[data-pdf-dialog]");
  await box.locator(".body:not([inert])").waitFor();
  await settle(page, 600);
  return { page, clip: await around(page, [box], 24) };
}

/**
 * Starts `decker mcp` on a folder, as the program of an assistant does. Gives how to call a
 * tool, and how to end it.
 */
async function assistant(rig, folder) {
  const program = spawn(rig.decker, ["mcp", "--root", folder], {
    stdio: ["pipe", "pipe", "inherit"],
    env: { ...process.env, DECKER_SETTINGS_FOLDER: rig.settingsFolder },
  });
  const waiting = new Map();
  createInterface({ input: program.stdout }).on("line", (line) => {
    const message = JSON.parse(line);
    waiting.get(message.id)?.(message.result ?? message.error);
  });
  const say = (message) => program.stdin.write(`${JSON.stringify({ jsonrpc: "2.0", ...message })}\n`);
  const ask = (method, params) =>
    new Promise((resolve) => {
      const id = waiting.size + 1;
      waiting.set(id, resolve);
      say({ id, method, params });
    });
  await ask("initialize", { protocolVersion: "2025-11-25", capabilities: {}, clientInfo: { name: "Your assistant", version: "1" } });
  say({ method: "notifications/initialized" });
  return {
    async call(name, values) {
      const answer = await ask("tools/call", { name, arguments: values });
      if (answer.isError !== false) throw new Error(JSON.stringify(answer));
    },
    end: () => program.stdin.end(),
  };
}

// ---- The pictures ----

// Each takes the rig, and gives the page to photograph, or `{ page, clip }` for a part of it.
const pictures = {
  // decker Library, first: it lists the documents opened before it, and its pictures show one paper alone.
  "library-bibliography": async (rig) => {
    // The paper is open too: the window names it, and filters by what it cites.
    await rig.openPaper();
    const { page } = await rig.library("Bibliography", "library.bib");
    await page.getByRole("option", { name: /ninety degrees/ }).click();
    await page.locator("article img.math").first().waitFor();
    await settle(page, 5000);
    return page;
  },
  "library-summary": async (rig) => {
    const { page } = await rig.library("Bibliography", "library.bib");
    await page.getByRole("option", { name: /ninety degrees/ }).click();
    await button(page, "Edit summary").click();
    await settle(page, 1500);
    return { page, clip: { x: 712, y: 45, width: 568, height: 700 } };
  },
  "library-proposal": async (rig) => {
    const { page, folder } = await rig.library("Bibliography", "library.bib");
    const helper = await assistant(rig, folder);
    await helper.call("propose_entry", {
      key: "okoro2023",
      fields: { number: "1", pages: "3--11", doi: "10.5555/nom.2023.3" },
      keywords: ["measurement", "pendulum"],
      summary:
        "**For you**: a gate sees the edge of the bob, so the time read is early by $d \\/ (2 v)$ (p. 5).\n\n- For a bob of 2 cm it is 0.4 % of the period: more than the drag in [@marsh2021]\n- Table 2 could not be read",
      why: "Read from the paper you attached.",
    });
    await page.getByRole("option", { name: /Timing gates/ }).click();
    await button(page, "Review").click();
    await settle(page, 1500);
    return { page, after: helper.end };
  },
  "library-notations": async (rig) => {
    const { page } = await rig.library("Notations", "notations.toml");
    await page.getByRole("article", { name: "amplitude" }).getByRole("button", { name: "Edit" }).click();
    await settle(page, 1500);
    return page;
  },
  "library-pictures": async (rig) => {
    // The paper is open too: a picture can be inserted in it.
    await rig.openPaper();
    const { page } = await rig.library("Pictures", "pictures/pictures.toml");
    await page.getByRole("option", { name: /light gate/ }).click();
    await page.locator("article img").waitFor();
    await settle(page, 3000);
    return page;
  },

  // decker Write
  "write-start": async (rig) => {
    const page = await rig.open("write");
    return startCard(page);
  },
  "write-window": async (rig) => {
    const page = await rig.open("write", await rig.copy("pendulum"));
    // The name of the language comes after the pages.
    await page.locator("button", { hasText: "English (United Kingdom)" }).waitFor();
    return page;
  },
  "write-first": async (rig) => {
    const page = await rig.open("write");
    answer(page, join(rig.work, "My first paper.dkw"));
    await button(page, "New document…").click();
    await page.waitForSelector(".sheet img");
    await page.keyboard.press("Control+Alt+1");
    await page.keyboard.type("Introduction");
    await page.keyboard.press("Enter");
    await page.keyboard.type("A pendulum that swings a little keeps time.");
    await settle(page);
    return { page, clip: { x: 0, y: 0, width: 1280, height: 330 } };
  },
  "write-complete": async (rig) => {
    const page = await rig.open("write", await rig.copy("pendulum"));
    await goTo(page, "The exact period");
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("End");
    await page.keyboard.type(", as in @");
    await settle(page);
    return { page, clip: { x: 220, y: 90, width: 1060, height: 400 } };
  },
  "write-formula": async (rig) => {
    const page = await rig.open("write", await rig.copy("pendulum"));
    // The second equation, by a click on it.
    const sheet = await page.locator(".sheet img").first().boundingBox();
    await page.mouse.click(sheet.x + sheet.width / 2, sheet.y + sheet.height * 0.47);
    await settle(page);
    if ((await page.getByText("Typst math").count()) === 0) throw new Error("no equation under the click");
    return page;
  },
  "write-figure": async (rig) => {
    const page = await rig.open("write", await rig.copy("pendulum"));
    await goTo(page, "Measurements");
    await settle(page);
    // A click on the drawing of the pendulum selects the figure whole.
    const sheet = await page.locator(".sheet img").first().boundingBox();
    await page.mouse.click(sheet.x + sheet.width * 0.5, sheet.y + sheet.height * 0.73);
    await settle(page);
    if ((await page.getByLabel("Alt text").count()) === 0) throw new Error("no figure under the click");
    // The title is at the very top of the window: a little lower, it is read whole.
    await page.mouse.move(700, 500);
    await page.mouse.wheel(0, -80);
    await settle(page);
    return page;
  },
  "write-table": async (rig) => {
    const page = await rig.open("write", await rig.copy("pendulum"));
    await endOfPaper(page);
    await menu(page, "Insert", "insertTable");
    await settle(page);
    const cells = ["Clock", "Swing", "Error", "Wall", "4°", "0.03 %", "Tower", "2°", "0.01 %"];
    for (const [rank, cell] of cells.entries()) {
      // Tab after the last cell would add a row.
      if (rank > 0) await page.keyboard.press("Tab");
      await page.keyboard.type(cell);
      await settle(page, 200);
    }
    // The caption, two rows up and over the header.
    for (let row = 0; row < 3; row += 1) {
      await page.keyboard.press("ArrowUp");
      await settle(page, 200);
    }
    await page.keyboard.type("Two clocks.");
    await menu(page, "View", "toggleInspector");
    await settle(page);
    // Back into a cell: the panel of tables shows while the caret is in one.
    await page.keyboard.press("ArrowDown");
    await settle(page);
    if ((await page.getByText("Header rows").count()) === 0) throw new Error("the caret is in no cell");
    return page;
  },
  "write-drawing": async (rig) => {
    const page = await rig.open("write", await rig.copy("pendulum"));
    await endOfPaper(page);
    await menu(page, "Insert", "insertDrawing");
    await settle(page, 2500);
    await button(page, "Rectangle").click();
    await settle(page);
    return page;
  },
  "write-bibliography": async (rig) => {
    await rig.smallLibrary();
    const page = await rig.open("write", await rig.copy("pendulum"));
    const manager = await popup(page, () => menu(page, "View", "toggleBibliography"));
    await button(manager, "Edit").click();
    await settle(manager);
    return manager;
  },
  "write-notations": async (rig) => {
    await rig.smallLibrary();
    const page = await rig.open("write", await rig.copy("pendulum"));
    const manager = await popup(page, () => menu(page, "View", "toggleNotations"));
    await manager.getByRole("button", { name: "Edit", exact: true }).nth(1).click();
    await settle(manager);
    return manager;
  },
  "write-notations-latex": async (rig) => {
    const page = await rig.open("write", await rig.copy("pendulum"));
    const manager = await popup(page, () => menu(page, "View", "toggleNotations"));
    await button(manager, "Import from LaTeX…").click();
    await manager
      .locator("textarea")
      .last()
      .fill("\\newcommand{\\vect}[1]{\\mathbf{#1}}\n\\newcommand{\\Rey}{\\mathrm{Re}}\n\\newacronym{cfd}{CFD}{computational fluid dynamics}");
    await button(manager, "Read preamble").click();
    await settle(manager);
    return { page: manager, clip: { x: 0, y: 0, width: 920, height: 340 } };
  },
  "write-spelling": async (rig) => {
    const page = await rig.open("write", await rig.copy("pendulum"));
    await goTo(page, "The exact period");
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("Home");
    await page.keyboard.type("The pendlum of a clock swings little. ");
    await page.keyboard.press("End");
    await settle(page, 6000);
    await page.keyboard.press("Home");
    for (let step = 0; step < 6; step++) await page.keyboard.press("ArrowRight");
    await settle(page);
    await page.keyboard.press("Shift+F10");
    await settle(page);
    return { page, clip: { x: 220, y: 90, width: 800, height: 470 } };
  },
  "write-language": async (rig) => {
    const page = await rig.open("write", await rig.copy("pendulum"));
    await page.locator("button", { hasText: "English (United Kingdom)" }).last().click();
    await settle(page);
    return { page, clip: { x: 820, y: 390, width: 460, height: 410 } };
  },
  "write-review": async (rig) => {
    const page = await rig.open("write", await rig.copy("pendulum"));
    await menu(page, "Review", "trackChanges");
    await endOfPaper(page);
    for (let step = 0; step < 5; step++) await page.keyboard.press("Shift+ArrowLeft");
    await page.keyboard.type(" so widely.");
    await settle(page);
    await menu(page, "View", "toggleReview");
    await page.keyboard.press("Home");
    await settle(page);
    for (let step = 0; step < 6; step++) await page.keyboard.press("Shift+ArrowRight");
    await settle(page);
    await page.keyboard.press("Control+Alt+m");
    await settle(page, 500);
    await page.keyboard.type("Say how this was measured?");
    await button(page, "Add").click();
    await settle(page);
    return page;
  },
  "write-compare": async (rig) => {
    const page = await rig.open("write", await rig.copy("pendulum"));
    await menu(page, "File", "toggleVersions");
    await page.getByPlaceholder("Description (optional)").fill("Sent to the group");
    await button(page, "Save version").click();
    await settle(page, 1500);
    await goTo(page, "The exact period");
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("Home");
    for (let step = 0; step < 3; step++) await page.keyboard.press("Shift+ArrowRight");
    await page.keyboard.type("With");
    await endOfPaper(page);
    await page.keyboard.type(" A longer rod helps.");
    await settle(page);
    await button(page, "Compare").click();
    await page.getByRole("region", { name: "Comparison" }).waitFor();
    await settle(page, 1500);
    await button(page, "Next change").click();
    await settle(page);
    return page;
  },
  "write-choices": async (rig) => {
    const folder = await rig.copy("pendulum");
    await bothChanged(folder);
    const page = await rig.open("write", folder);
    await page.locator("[data-difference]").first().waitFor();
    await settle(page);
    return page;
  },
  "write-versions": async (rig) => {
    const page = await rig.open("write", await rig.copy("pendulum"));
    await menu(page, "File", "toggleVersions");
    await page.getByPlaceholder("Description (optional)").fill("First draft");
    await button(page, "Save version").click();
    await settle(page, 1500);
    await endOfPaper(page);
    await page.keyboard.type(" A longer rod helps.");
    await settle(page);
    await page.getByPlaceholder("Description (optional)").fill("After the group meeting");
    await button(page, "Save version").click();
    await settle(page, 1500);
    return page;
  },
  "write-layout": async (rig) => {
    const page = await rig.open("write", await rig.copy("pendulum"));
    await menu(page, "View", "toggleOutline");
    await menu(page, "View", "toggleDocument");
    await page.getByLabel(/^Base layout/).selectOption({ label: "IEEE journal" });
    // In two columns the paper fits on one page: this is how the new layout is known to be drawn.
    await page.getByText("1 page", { exact: true }).first().waitFor();
    await settle(page, 1500);
    await page.getByLabel(/^Base layout/).scrollIntoViewIfNeeded();
    // Off the page: the mouse resting there shows a tooltip over the title.
    await page.mouse.move(4, 60);
    await settle(page, 600);
    return page;
  },
  "write-export": async (rig) => {
    const page = await rig.open("write", await rig.copy("pendulum"));
    await openMenu(page, "File");
    await settle(page, 400);
    return { page, clip: { x: 0, y: 0, width: 640, height: 470 } };
  },
  "write-pdf": async (rig) => pdfBox(await rig.open("write", await rig.copy("pendulum"))),
  "write-pdf-standard": async (rig) => {
    const page = await rig.open("write", await rig.copy("pendulum"));
    await pdfBox(page);
    await page.getByLabel("PDF standard").selectOption("ua-1");
    await page.locator(".problems").waitFor();
    return pdfBox(page, false);
  },
  "write-source": async (rig) => {
    const page = await rig.open("write", await rig.copy("pendulum"));
    await menu(page, "View", "toggleOutline");
    await menu(page, "View", "toggleSource");
    await settle(page);
    return page;
  },
  "write-source-typst": async (rig) => {
    const page = await rig.open("write", await rig.copy("pendulum"));
    await menu(page, "View", "toggleOutline");
    await menu(page, "View", "toggleSource");
    const source = page.locator("[data-pane=source]");
    await source.getByRole("button", { name: "Typst", exact: true }).click();
    const equation = source.locator(".cm-line", { hasText: "<eq:" }).first();
    await equation.click();
    await settle(page);
    return page;
  },
  "write-labels": async (rig) => {
    const page = await rig.open("write", await rig.copy("pendulum"));
    await menu(page, "View", "showLabels");
    await page.locator("[data-label-mark]").first().waitFor();
    await settle(page);
    return page;
  },
  "write-chapters": async (rig) => {
    const page = await rig.open("write", await rig.copy("pendulum"));
    await menu(page, "Edit", "chaptersInFiles");
    await page.locator("[data-pane=outline] svg").first().waitFor();
    await page.locator("[data-pane=outline] button").nth(1).click();
    await page.keyboard.press("F4");
    await page.locator("[data-field=chapterFile]").waitFor();
    await settle(page);
    return { page, clip: { x: 0, y: 0, width: 1280, height: 420 } };
  },
  "write-find": async (rig) => {
    const page = await rig.open("write", await rig.copy("pendulum"));
    await page.keyboard.press("Control+f");
    await page.keyboard.type("swing");
    // Enter goes to a result once there are some.
    await page.getByText("7 results", { exact: true }).waitFor();
    await page.keyboard.press("Enter");
    await settle(page);
    return { page, clip: { x: 0, y: 0, width: 1280, height: 420 } };
  },
  "write-palette": async (rig) => {
    const page = await rig.open("write", await rig.copy("pendulum"));
    await page.keyboard.press("Control+Shift+p");
    await page.keyboard.type("list of");
    await settle(page);
    return { page, clip: { x: 300, y: 60, width: 680, height: 330 } };
  },
  "write-macros": async (rig) => {
    const page = await rig.open("write", await rig.copy("pendulum"));
    await menu(page, "Macros", "toggleMacros");
    await menu(page, "Macros", "newMacro");
    await page.locator(".veil input").first().fill("headings");
    await page.keyboard.press("Enter");
    await settle(page);
    await button(page, "Run").click();
    // The first macro asks which Python: the one that decker would take.
    await page.locator("[data-python]").filter({ hasText: "In use" }).click();
    await page.locator("[data-outcome=Done]").waitFor();
    await settle(page);
    return page;
  },
  "write-python": async (rig) => {
    const page = await rig.open("write", await rig.copy("pendulum"));
    await menu(page, "Macros", "macroInterpreter");
    const list = page.getByRole("dialog", { name: "Python interpreter" });
    await list.locator("[data-python]", { hasText: "In use" }).waitFor();
    await settle(page);
    return { page, clip: await around(page, [list], 24) };
  },
  "write-diagnostics": async (rig) => {
    const page = await rig.open("write", await rig.copy("pendulum"));
    await openMenu(page, "Help");
    await settle(page, 400);
    return { page, clip: { x: 200, y: 0, width: 640, height: 260 } };
  },
  "write-recording": async (rig) => {
    const page = await rig.open("write", await rig.copy("pendulum"));
    await menu(page, "Help", "recordProblem");
    await settle(page);
    return { page, clip: { x: 0, y: 740, width: 640, height: 60 }, after: () => button(page, "Stop and save").click() };
  },

  // decker Stage
  "stage-start": async (rig) => {
    const page = await rig.open("stage");
    return startCard(page);
  },
  "stage-window": async (rig) => {
    const page = await rig.open("stage", await rig.copy("pendulum-talk"));
    await slide(page, 2);
    await settle(page);
    return page;
  },
  "stage-text": async (rig) => {
    const page = await rig.open("stage", await rig.copy("pendulum-talk"));
    await slide(page, 2);
    await menu(page, "Slide", "newSlide");
    await settle(page);
    await clickElement(page, 0, 2);
    await page.keyboard.type("What the clock says");
    await page.keyboard.press("Escape");
    await clickElement(page, 1, 2);
    await page.keyboard.type("A clock loses time");
    await page.keyboard.press("Enter");
    await page.keyboard.type("Its swing changes");
    await settle(page);
    return page;
  },
  "stage-element": async (rig) => {
    const page = await rig.open("stage", await rig.copy("pendulum-talk"));
    await slide(page, 3);
    await clickElement(page, 2);
    await settle(page);
    return page;
  },
  "stage-colors": async (rig) => {
    const page = await rig.open("stage", await rig.copy("pendulum-talk"));
    await slide(page, 2);
    await menu(page, "Insert", "insertRectangle");
    const swatch = page.locator('[data-element-panel] [data-role="color1"]').first();
    await swatch.click();
    await settle(page);
    return { page, clip: await around(page, [page.locator("[data-element-panel] fieldset", { has: page.locator('[data-role="color1"]') }).first()], 10) };
  },
  "stage-plate": async (rig) => {
    const folder = await rig.copy("pendulum-talk");
    const file = join(folder, "presentation.toml");
    // The second slide, with its picture, on a dark background.
    const [head, first, second, ...rest] = (await readFile(file, "utf8")).split("[[slides]]\n");
    await writeFile(file, [head, first, `background = "#0b3d5c"\n${second}`, ...rest].join("[[slides]]\n"));
    const page = await rig.open("stage", folder);
    await slide(page, 2);
    const picture = page.locator("rect.frame[data-element]").nth(2);
    await clickElement(page, 2);
    return { page, clip: await around(page, [picture, page.locator("[data-element-panel] label", { has: page.locator("[data-plate]") })], 24) };
  },
  "stage-insert": async (rig) => {
    const page = await rig.open("stage", await rig.copy("pendulum-talk"));
    await openMenu(page, "Insert");
    await settle(page, 400);
    return { page, clip: { x: 0, y: 0, width: 640, height: 800 } };
  },
  "stage-arrange": async (rig) => {
    const page = await rig.open("stage", await rig.copy("pendulum-talk"));
    await slide(page, 3);
    await settle(page);
    await page.keyboard.press("Control+a");
    await openMenu(page, "Arrange");
    await settle(page, 400);
    return { page, clip: { x: 0, y: 0, width: 1000, height: 790 } };
  },
  "stage-builds": async (rig) => {
    const page = await rig.open("stage", await rig.copy("pendulum-talk"));
    await slide(page, 3);
    await clickElement(page, 1);
    await button(page, "Appear on next click").click();
    await settle(page);
    await page.getByText("Slide builds").scrollIntoViewIfNeeded();
    await settle(page, 400);
    return page;
  },
  "stage-layout-choice": async (rig) => {
    const page = await rig.open("stage", await rig.copy("pendulum-talk"));
    await slide(page, 2);
    await page.locator("[data-field=layout]").click();
    await page.locator("[data-layout-picture]").first().waitFor();
    await settle(page);
    return page;
  },
  "stage-layouts": async (rig) => {
    const page = await rig.open("stage", await rig.copy("pendulum-talk"));
    await slide(page, 2);
    await menu(page, "Slide", "editLayouts");
    await settle(page);
    return page;
  },
  "stage-notations": async (rig) => {
    await rig.smallLibrary();
    const page = await rig.open("stage", await rig.copy("pendulum-talk"));
    await slide(page, 2);
    const manager = await popup(page, () => menu(page, "View", "toggleNotations"));
    await button(manager, "Dock").click();
    await page.getByRole("region", { name: "Notations" }).waitFor();
    await settle(page);
    return page;
  },
  "stage-pdf": async (rig) => pdfBox(await rig.open("stage", await rig.copy("pendulum-talk"))),
  "stage-slides-from": async (rig) => {
    const page = await rig.open("stage", await rig.copy("pendulum-talk"));
    answer(page, await rig.copy("pendulum-talk"));
    await menu(page, "Slide", "slidesFrom");
    await settle(page, 2500);
    const slides = page.getByRole("dialog").locator("img");
    await slides.nth(1).click();
    await slides.nth(3).click();
    await settle(page, 500);
    return { page, clip: await around(page, [page.getByRole("dialog").last()], 0) };
  },
  "stage-chart": async (rig) => {
    const page = await rig.open("stage", await rig.copy("pendulum-talk"));
    await slide(page, 2);
    await menu(page, "Slide", "newSlide");
    await settle(page);
    await menu(page, "Insert", "insertChart");
    const cell = (row, column) => page.locator(`[data-chart-cell="${row},${column}"]`);
    const rows = [["", "Short", "Long"], ["10°", "1.42", "2.01"], ["45°", "1.47", "2.09"], ["90°", "1.67", "2.37"]];
    for (const [row, values] of rows.entries())
      for (const [column, value] of values.entries()) if (row > 0 || column > 0) await cell(row - 1, column - 1).fill(value);
    await cell(1, 1).focus();
    await settle(page, 6000);
    return page;
  },
  "stage-plot": async (rig) => {
    const page = await rig.open("stage", await rig.copy("pendulum-talk"));
    await slide(page, 2);
    await menu(page, "Slide", "newSlide");
    await settle(page);
    // The first plot reads the drawing packages: a few seconds in a development build.
    await menu(page, "Insert", "insertPlot");
    await settle(page, 6000);
    return page;
  },
  "stage-assistant": async (rig) => {
    const folder = await rig.copy("pendulum-talk");
    const page = await rig.open("stage", folder);
    const helper = await assistant(rig, folder);
    await helper.call("edit_presentation", {
      document: folder,
      label: "A shorter title and a closing slide",
      propose: true,
      edits: [
        { op: "replace_text", find: "The period grows with the amplitude", with: "Wider is slower" },
        { op: "add_slide", fill: { title: "What to remember", body: "- Small swings keep time\n- At 90°, 18 % longer" } },
      ],
    });
    await settle(page, 3000);
    return { page, after: helper.end };
  },

  // decker Talk
  "talk-start": async (rig) => {
    const page = await rig.open("talk");
    return startCard(page);
  },
  "talk-presenter": async (rig) => {
    const page = await rig.open("talk", await rig.copy("pendulum-talk"));
    await page.keyboard.press("ArrowRight");
    await page.keyboard.press("ArrowRight");
    await settle(page, 1500);
    return page;
  },
  "talk-pen": async (rig) => {
    const page = await rig.open("talk", await rig.copy("pendulum-talk"));
    await page.keyboard.press("ArrowRight");
    await page.keyboard.press("ArrowRight");
    await settle(page);
    await page.keyboard.press("p");
    const box = await page.locator("[data-screen=current]").boundingBox();
    const point = (turn) => [box.x + box.width * (0.73 + 0.13 * Math.cos(turn)), box.y + box.height * (0.54 + 0.2 * Math.sin(turn))];
    await page.mouse.move(...point(0));
    await page.mouse.down();
    for (let step = 1; step <= 31; step++) await page.mouse.move(...point(step / 4.9));
    await page.mouse.up();
    await settle(page);
    return { page, clip: { x: 0, y: 70, width: 770, height: 625 } };
  },
  "talk-keys": async (rig) => {
    const page = await rig.open("talk", await rig.copy("pendulum-talk"));
    // High enough for the whole list.
    await page.setViewportSize({ width: 1280, height: 1000 });
    await page.keyboard.press("F1");
    await settle(page);
    return { page, clip: await around(page, [page.locator("[data-talk-help]")], 0) };
  },
  "talk-pdf": async (rig) => {
    const talk = await rig.copy("pendulum-talk");
    const pdf = `${talk}.pdf`;
    execFileSync(rig.decker, ["typeset", talk, "-o", pdf]);
    const page = await rig.open("talk", pdf);
    await settle(page, 1500);
    return page;
  },
  "write-show-in": async (rig) => {
    const page = await rig.open("write", await rig.copy("pier"));
    // The second paragraph under the heading is the one that is only in one edition.
    await goTo(page, "Result");
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("ArrowDown");
    await menu(page, "Format", "onlyIn");
    await page.locator("[data-field=only]").waitFor();
    await settle(page);
    return { page, clip: { x: 0, y: 0, width: 1280, height: 440 } };
  },
  "write-editions": async (rig) => {
    const page = await rig.open("write", await rig.copy("pier"));
    await menu(page, "View", "toggleDocument");
    await page.locator("[data-field=editions]").scrollIntoViewIfNeeded();
    await page.mouse.move(4, 60);
    await settle(page);
    return page;
  },
  "write-pdf-edition": async (rig) => pdfBox(await rig.open("write", await rig.copy("pier"))),
  "write-pdf-all": async (rig) => {
    const page = await rig.open("write", await rig.copy("pier"));
    await page.keyboard.press("Control+Shift+E");
    await page.locator("[data-pdf-dialog] [data-field=edition]").selectOption({ label: "All editions" });
    return pdfBox(page, false);
  },
};

// ---- Taking them ----

const wanted = process.argv.slice(2);
const chosen = Object.entries(pictures).filter(([name]) => wanted.length === 0 || wanted.some((part) => name.includes(part)));
await mkdir(images, { recursive: true });
const rig = await start().catch((error) => {
  console.error(error.message);
  process.exit(1);
});
let failed = 0;
for (const [name, steps] of chosen) {
  try {
    await rig.forgetSettings();
    const result = await steps(rig);
    const { page, clip, after } = "page" in result ? result : { page: result };
    // The caret blinks: it is shown steady, so that a picture does not depend on the moment.
    await page.addStyleTag({ content: ".caret { animation: none !important; opacity: 1 !important; }" });
    const file = join(images, `${name}.png`);
    await writeFile(file, await page.screenshot({ clip }));
    execFileSync("python3", [
      "-c",
      "import sys; from PIL import Image; f = sys.argv[1]; Image.open(f).convert('RGB').quantize(256, method=Image.Quantize.MAXCOVERAGE, kmeans=1, dither=Image.Dither.NONE).save(f, optimize=True)",
      file,
    ]);
    // What the server goes on doing for every window (a recording) is stopped.
    if (after) {
      await after();
      await settle(page);
    }
    console.log(name);
    await page.context().close();
  } catch (error) {
    failed++;
    console.error(`${name}: ${String(error.message).split("\n").slice(0, 3).join(" ")}`);
  }
}
await rig.stop();
process.exit(failed === 0 ? 0 : 1);
