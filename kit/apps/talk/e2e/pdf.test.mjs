// decker Talk presenting what is not a decker presentation, or not opened by Talk: a PDF made
// elsewhere (a Beamer talk, a PowerPoint export, in e2e/pdf with their sources), and the
// presentation decker Stage edits, followed with its unsaved changes. Also the layers a
// speaker puts over any of them: the pen, a white screen, a freeze.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { cp, mkdtemp, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { after, before, test } from "node:test";
import { isFitted, pictureIn } from "../../ui/e2e/pictures.mjs";
import { png } from "../../ui/smoke/person.mjs";
import { start, until } from "./harness.mjs";

const pdfs = join(fileURLToPath(new URL(".", import.meta.url)), "pdf");

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** The moment a screen shows, as "slide:click" (empty while none). */
const momentOf = (page, name) => page.locator(`[data-screen=${name}]`).getAttribute("data-moment");

/** The place the presenter reads: "Page 2 of 6". */
const placeOf = async (page) => (await page.locator("[data-place]").innerText()).replace(/\s+/g, " ").trim();

/** Waits until the place reads as given. */
const placeIs = (page, wanted) => until(async () => (await placeOf(page)) === wanted, `the place "${wanted}"`);

/** Opens the audience's window from the presenter's bar, and gives its page. */
async function openAudience(page) {
  const [audience] = await Promise.all([page.waitForEvent("popup"), page.locator("[data-command=openAudience]").click()]);
  audience.on("pageerror", (error) => {
    throw error;
  });
  await audience.waitForSelector("[data-screen=audience] img");
  return audience;
}

/** Waits until a screen shows a moment: its picture is asked for once the talk has moved. */
const shows = (page, name, moment) => until(async () => (await momentOf(page, name)) === moment, `${moment} on the screen ${name}`);

/** Waits until the audience shows what the presenter shows. */
const followed = (page, audience) =>
  until(async () => (await momentOf(audience, "audience")) === (await momentOf(page, "current")), "the audience to follow");

test("a page with a picture is drawn, and the picture is smooth", async () => {
  // The sample as a PDF, with a picture large enough to be a plot in the place of its small one.
  const crates = fileURLToPath(new URL("../../../crates", import.meta.url));
  const folder = await mkdtemp(join(tmpdir(), "decker-talk-pdf-"));
  await cp(join(crates, "decker-typeset/tests/samples/talk"), join(folder, "talk"), { recursive: true });
  await writeFile(join(folder, "talk/tank.png"), png(1600, 1000));
  const decker = process.env.DECKER ?? join(crates, "../target/debug/decker");
  execFileSync(decker, ["typeset", join(folder, "talk"), "--edition", "all", "-o", join(folder, "talk.pdf")], { stdio: "ignore" });
  const { page } = await rig.openFile(join(folder, "talk.pdf"));
  await page.keyboard.type("3");
  await page.keyboard.press("Enter");
  await placeIs(page, "Page 3 of 3");
  await shows(page, "current", "2:0");
  const shown = page.locator("[data-screen=current] img");
  // A page whose SVG cannot be read has no size.
  await until(() => shown.last().evaluate((img) => img.complete && img.naturalWidth > 0), "the page to be drawn");
  const svg = await shown.last().evaluate(async (img) => (await fetch(img.src)).text());
  assert.match(svg, /image-rendering: auto"/);
  assert.doesNotMatch(svg, /pixelated/);
  // Made for the size of each view: there, in the strip and, one page before, as the next one.
  await until(() => isFitted(shown.last()), "a picture made for the page shown");
  await until(() => isFitted(page.locator("[data-strip-slide='3'] img")), "a small picture in the strip");
  await page.keyboard.press("ArrowLeft");
  await placeIs(page, "Page 2 of 3");
  await until(() => isFitted(page.locator("[data-screen=next] img").last()), "a small picture of the next page");
  await page.close();
});

test("the slide shown, the next one and the audience have pictures made for their size", async () => {
  // The slide with the picture is in the talk here, and the picture appears at a click: the slide is in layers.
  const steps = "radius = 0.1\n\n[[slides.elements.steps]]\nopacity = 0.0\n\n[[slides.elements.steps]]\nat = 1\nopacity = 1.0\n";
  const { page } = await rig.open(1, async (folder, toml) => {
    await writeFile(join(folder, "tank.png"), png(1600, 1000));
    return toml.replace('only = ["handout"]\n', "").replace("radius = 0.1\n", steps);
  });
  /** The layer of a screen that has the picture; `null` when none has. */
  const pictured = async (window, name) => {
    for (const image of await window.locator(`[data-screen=${name}] [data-layer-element] img`).all()) {
      if (await pictureIn(image).catch(() => null)) return image;
    }
    return null;
  };
  await until(() => page.locator("[data-strip-slide='2'] img").count(), "the strip");
  // The clicks of the second slide, until the third is next.
  await page.keyboard.type("2");
  await page.keyboard.press("Enter");
  await until(async () => {
    const image = await pictured(page, "next");
    if (!image) await page.keyboard.press("ArrowRight");
    return image && (await isFitted(image));
  }, "a small picture of the next slide");
  await page.keyboard.type("3");
  await page.keyboard.press("Enter");
  /** Whether the picture of a screen is made for it; the picture may be another one by the time it is looked at. */
  const fitted = async (window, name) => isFitted(await pictured(window, name)).catch(() => false);
  await until(() => fitted(page, "current"), "a picture made for the slide shown");
  const audience = await openAudience(page);
  for (const [width, height] of [[640, 360], [2560, 1440]]) {
    await audience.setViewportSize({ width, height });
    await until(() => fitted(audience, "audience"), `a picture made for a screen of ${width} pixels`);
  }
  await page.close();
});

test("nothing moves in the presenter's window when the audience's screen is black or frozen", async () => {
  const { page } = await rig.open();
  // The narrowest window the bar has one line of buttons in: the place and a badge do not fit side by side.
  await page.setViewportSize({ width: 1200, height: 800 });
  const top = async () => (await page.locator("[data-screen=current]").boundingBox()).y;
  const before = await top();
  await page.keyboard.press("b");
  await page.locator("[data-black-shown]").waitFor();
  assert.equal(await top(), before);
  await page.keyboard.press("b");
  await page.keyboard.press("f");
  await page.locator("[data-frozen-shown]").waitFor();
  assert.equal(await top(), before);
  await page.close();
});

test("a Beamer PDF is presented page by page, in both windows", async () => {
  const { page } = await rig.openFile(join(pdfs, "beamer.pdf"));
  await placeIs(page, "Page 1 of 6");
  const audience = await openAudience(page);
  await followed(page, audience);
  await page.keyboard.press("ArrowRight");
  await placeIs(page, "Page 2 of 6");
  await shows(audience, "audience", "1:0");
  // A page is reached by its number, and R goes back to where the talk was.
  await page.keyboard.type("5");
  await page.keyboard.press("Enter");
  await placeIs(page, "Page 5 of 6");
  await shows(audience, "audience", "4:0");
  await page.keyboard.press("r");
  await placeIs(page, "Page 2 of 6");
  // The next page shows beside the current one.
  await shows(page, "next", "2:0");
});

test("a PowerPoint export is presented, and its notes are written beside it", async () => {
  // A copy, so that the file of notes is written beside it, not in the repository.
  const folder = await mkdtemp(join(tmpdir(), "decker-talk-pdf-"));
  await cp(join(pdfs, "deck.pdf"), join(folder, "deck.pdf"));
  await writeFile(join(folder, "deck.notes.md"), "# 1\n\nWelcome them.\n");
  const { page } = await rig.openFile(join(folder, "deck.pdf"));
  await placeIs(page, "Page 1 of 3");
  assert.match(await page.locator("[data-speaker-notes]").innerText(), /Welcome them\./);
  // The overview (O) shows every page, to go to one.
  await page.keyboard.press("o");
  await page.locator("[data-overview-slide='3']").click();
  await placeIs(page, "Page 3 of 3");
  const edit = page.getByRole("button", { name: "Edit note" });
  const editor = page.locator("[data-note-editor]");
  // Escape closes the box, from its field and from its buttons, and the talk goes on.
  await edit.click();
  await page.keyboard.press("Escape");
  await editor.waitFor({ state: "detached" });
  await edit.click();
  await page.keyboard.press("Tab");
  await page.keyboard.press("Escape");
  await editor.waitFor({ state: "detached" });
  await placeIs(page, "Page 3 of 3");
  await edit.click();
  await page.locator("[data-note-editor]").fill("Show the chart, then *stop*.");
  await page.getByRole("button", { name: "Save" }).click();
  await until(async () => (await readFile(join(folder, "deck.notes.md"), "utf8")).includes("# 3"), "the note written");
  const notes = await readFile(join(folder, "deck.notes.md"), "utf8");
  assert.match(notes, /# 1\n\nWelcome them\./);
  assert.match(notes, /# 3\n\nShow the chart, then \*stop\*\./);
  // Another page clicked while a note is written keeps it, as Save does; so does the end of the talk.
  const written = (text) => until(async () => (await readFile(join(folder, "deck.notes.md"), "utf8")).includes(text), `the note “${text}” written`);
  await edit.click();
  await editor.fill("Ask who has seen one.");
  await page.locator("[data-strip-slide='1']").click();
  await placeIs(page, "Page 1 of 3");
  await editor.waitFor({ state: "detached" });
  await written("# 3\n\nAsk who has seen one.");
  assert.match(await page.locator("[data-speaker-notes]").innerText(), /Welcome them\./, "the note of the page shown");
  await edit.click();
  await editor.fill("Welcome them all.");
  await page.getByRole("button", { name: "End", exact: true }).click();
  await page.locator(".start").waitFor();
  await written("# 1\n\nWelcome them all.");
});

test("Beamer's notes on the second screen: the audience sees the left half", async () => {
  const { page } = await rig.openFile(join(pdfs, "beamer-notes.pdf"));
  const audience = await openAudience(page);
  await followed(page, audience);
  const ratio = async (where, name) => {
    const box = await where.locator(`[data-screen=${name}] img`).first().boundingBox();
    // The picture may not be on the page yet: it has no box then, and is asked for again.
    return box ? box.width / box.height : 0;
  };
  // The page is twice as wide as a slide; the audience sees a slide (4:3).
  await until(async () => Math.abs((await ratio(audience, "audience")) - 4 / 3) < 0.05, "the left half");
  // The right half is the presenter's notes; its picture is asked for apart, and may come later.
  await page.locator("[data-notes-page] img").waitFor();
});

test("the pen draws on the presenter's slide and the audience sees it; C clears it", async () => {
  const { page } = await rig.openFile(join(pdfs, "deck.pdf"));
  const audience = await openAudience(page);
  await followed(page, audience);
  await page.keyboard.press("p");
  const box = await page.locator("[data-talk-screen=current] [data-ink-input]").boundingBox();
  await page.mouse.move(box.x + box.width * 0.2, box.y + box.height * 0.5);
  await page.mouse.down();
  for (let step = 1; step <= 10; step += 1) await page.mouse.move(box.x + box.width * (0.2 + step * 0.05), box.y + box.height * 0.5);
  await page.mouse.up();
  const inkOf = async () => Number(await audience.locator("[data-talk-screen=audience] [data-ink]").getAttribute("data-ink"));
  const strokes = { count: inkOf };
  await until(async () => (await strokes.count()) === 1, "the stroke in the audience's window");
  // The ink belongs to its page: on the next page there is none, coming back it is there.
  await page.keyboard.press("ArrowRight");
  await shows(audience, "audience", "1:0");
  assert.equal(await strokes.count(), 0);
  await page.keyboard.press("ArrowLeft");
  await until(async () => (await strokes.count()) === 1, "the stroke back with its page");
  await page.keyboard.press("Control+z");
  await until(async () => (await strokes.count()) === 0, "the stroke undone");
  await page.mouse.move(box.x + box.width * 0.3, box.y + box.height * 0.3);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width * 0.5, box.y + box.height * 0.6);
  await page.mouse.up();
  await until(async () => (await strokes.count()) === 1, "a stroke again");
  await page.keyboard.press("c");
  await until(async () => (await strokes.count()) === 0, "the page cleared");
});

test("W whitens the audience's screen, F freezes it while the presenter moves on", async () => {
  const { page } = await rig.openFile(join(pdfs, "beamer.pdf"));
  const audience = await openAudience(page);
  await followed(page, audience);
  await page.keyboard.press("w");
  await page.waitForSelector("[data-white-shown]");
  await audience.waitForSelector("[data-talk-screen=audience] [data-white]");
  await page.keyboard.press("w");
  await until(async () => (await audience.locator("[data-white]").count()) === 0, "the white screen gone");

  await page.keyboard.press("f");
  await page.waitForSelector("[data-frozen-shown]");
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowRight");
  await placeIs(page, "Page 3 of 6");
  await audience.waitForTimeout(400);
  assert.equal(await momentOf(audience, "audience"), "0:0", "the audience stays on the frozen page");
  await page.keyboard.press("f");
  await until(async () => (await momentOf(audience, "audience")) === "2:0", "the audience to catch up");
});

test("F1 lists the keys of a speaker; a rehearsal keeps the time of each page", async () => {
  const { page } = await rig.openFile(join(pdfs, "deck.pdf"));
  await page.keyboard.press("F1");
  const help = page.locator("[data-talk-help]");
  await help.waitFor();
  for (const words of ["White screen", "Freeze", "Pen", "Highlighter", "Eraser", "Laser pointer", "Swap screens"]) {
    assert.match(await help.innerText(), new RegExp(words));
  }
  await page.keyboard.press("Escape");
  await help.waitFor({ state: "detached" });
  // Escape closed the help, not the talk.
  await placeIs(page, "Page 1 of 3");

  await page.locator("[data-command=talkRehearse]").click();
  await page.waitForSelector("[data-rehearsing]");
  await page.waitForTimeout(300);
  await page.keyboard.press("ArrowRight");
  await placeIs(page, "Page 2 of 3");
  await page.locator("[data-command=talkRehearse]").click();
  const rehearsal = page.locator("[data-rehearsal]");
  await rehearsal.waitFor();
  assert.match(await rehearsal.innerText(), /Slide 1: 0:0\d/);
  assert.match(await rehearsal.innerText(), /Slide 2:/);
});

test("presenting from decker Stage follows its unsaved changes, and tells Stage where it stopped", async () => {
  const folder = await rig.copy();
  const saved = await readFile(join(folder, "presentation.toml"), "utf8");
  const stage = await rig.client();
  const opened = await stage.call({ type: "Open", value: { path: folder, author: "Stage" } });
  assert.equal(opened.type, "Opened");
  const session = opened.value.session;
  // Stage adds a slide, not saved.
  await stage.call({ type: "SlidesRun", value: { session, command: { type: "AddSlide", value: { layout: null } } } });
  const model = await until(async () => {
    const reply = await stage.call({ type: "SlidesModel", value: { session } });
    return reply.value.slides.length === 6 && reply.value;
  }, "the slide added");
  // The slide added comes after the first: the talk starts there.
  const second = model.slides[1].id;

  const page = await rig.follow(session, second);
  await page.waitForSelector("[data-screen=current] img");
  // The talk starts on the slide asked, the one not yet saved, and counts it.
  await placeIs(page, "Slide 2 of 4");
  // An edit made in Stage during the talk shows at once.
  await stage.call({ type: "SlidesRun", value: { session, command: { type: "AddSlide", value: { layout: null } } } });
  await until(async () => (await placeOf(page)).includes("of 5"), "the talk to count the new slide");
  assert.equal(await readFile(join(folder, "presentation.toml"), "utf8"), saved, "nothing was saved");

  await page.keyboard.press("End");
  await until(async () => (await placeOf(page)).startsWith("Slide 5"), "the last slide");
  const told = stage.pushes.length;
  await page.keyboard.press("Escape");
  const presented = await until(
    () => stage.pushes.slice(told).find((push) => push.event.type === "Window" && push.event.value.type === "Presented"),
    "Stage to be told where the talk stopped",
  );
  // The talk stopped on the last slide, which is neither the one it started from nor a draft.
  const last = presented.event.value.value.slide;
  assert.equal(typeof last, "number");
  assert.notEqual(last, second);
  stage.close();
});
