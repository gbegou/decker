// The scenes of decker Write: what `walk.mjs` takes pictures of.

import { mkdir, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { answer, choose, everyMenu, openMenu, RECENT } from "./steps.mjs";
import { paperFolder } from "./samples.mjs";

const DOCKED = { "decker.panels": JSON.stringify({ notations: "docked", bibliography: "docked" }), "decker.author": "Ana Lopes" };

/** Opens the paper and waits for its first page. */
async function paper(open, change, stored = DOCKED) {
  const folder = await paperFolder(change);
  const page = await open(folder, stored);
  await page.waitForSelector(".sheet img");
  return page;
}

/** Puts the caret in a section, by the outline. */
const goTo = (page, title) => page.locator("nav.outline button", { hasText: title }).first().click();

/** Selects the block under a heading, some lines down, and opens the panel of properties. */
async function down(page, title, lines) {
  await goTo(page, title);
  for (let line = 0; line < lines; line += 1) await page.keyboard.press("ArrowDown");
}

/** Scrolls the pages. */
const scroll = (page, y) => page.locator(".sheet").first().evaluate((sheet, y) => {
  let box = sheet.parentElement;
  while (box && box.scrollHeight <= box.clientHeight + 2) box = box.parentElement;
  box?.scrollTo(0, y);
}, y);

/** Opens every group of the panel of the document that is folded. */
async function unfoldAll(panel) {
  const folded = panel.locator("[data-group] legend button[aria-expanded=false]");
  while ((await folded.count()) > 0) await folded.first().click();
}

export const writeScenes = {
  async start({ open, step }) {
    const page = await open(null, { "decker.recent": RECENT, "decker.author": "Ana Lopes" });
    await step("start", () => page.getByRole("heading", { name: "decker Write" }).waitFor());
    await step("focus", async () => {
      for (let i = 0; i < 2; i += 1) await page.keyboard.press("Tab");
    });
    await step("hover", () => page.locator("button.recent").nth(1).hover());
    await step("join", () => page.getByRole("button", { name: "Join shared document…" }).click());
    await step("failed", async () => {
      answer(page, "/nowhere/at/all.dkw");
      await page.getByRole("button", { name: "Open…" }).click();
      await page.getByRole("alert").waitFor();
    });
  },
  async first({ open, step }) {
    const page = await open(null);
    await step("empty-start", () => page.getByRole("heading", { name: "decker Write" }).waitFor());
  },
  async editor({ open, step }) {
    const page = await paper(open);
    await step("page", () => page.waitForTimeout(800));
    await step("second", () => scroll(page, 900));
    await step("third", () => scroll(page, 1900));
    await step("last", () => scroll(page, 99999));
    await step("typing", async () => {
      await scroll(page, 0);
      await goTo(page, "Introduction");
      await page.keyboard.press("ArrowDown");
      await page.keyboard.press("End");
      await page.keyboard.press("Shift+Home");
    });
    await step("toolbar-hover", () => page.locator("[data-command=italic]").hover());
  },
  async menus({ open, step }) {
    const page = await paper(open);
    await everyMenu(page, step);
    await step("menu-hover", async () => {
      await openMenu(page, "Format");
      await page.locator("[data-menu-command=highlight]").hover();
    });
    await page.keyboard.press("Escape");
    await step("focus-toolbar", async () => {
      await page.locator("[data-command=bold]").focus();
      await page.keyboard.press("Tab");
    });
  },
  async bars({ open, step }) {
    const page = await paper(open);
    await step("find", async () => {
      await page.keyboard.press("Control+f");
      await page.getByRole("search").getByRole("textbox", { name: "Find" }).fill("ridge");
      await page.waitForTimeout(400);
    });
    await page.keyboard.press("Escape");
    await step("palette", async () => {
      await page.keyboard.press("Control+Shift+p");
      await page.keyboard.type("in");
    });
    await page.keyboard.press("Escape");
    await step("link", async () => {
      await goTo(page, "Introduction");
      await page.keyboard.press("ArrowDown");
      await page.keyboard.press("Home");
      await page.keyboard.press("Control+Shift+ArrowRight");
      await choose(page, "Format", "link");
    });
    await page.keyboard.press("Escape");
    await step("color", () => choose(page, "Format", "textColor"));
    await page.keyboard.press("Escape");
    await step("help", () => page.keyboard.press("F1"));
    await page.keyboard.press("Escape");
    await step("pdf", () => choose(page, "File", "exportPdf"));
    await page.keyboard.press("Escape");
    await step("settings", () => choose(page, "File", "settings"));
    await page.keyboard.press("Escape");
  },
  async document({ open, step }) {
    const page = await paper(open);
    await step("panel", () => choose(page, "View", "toggleDocument"));
    const panel = page.getByRole("region", { name: "Document" });
    await step("groups", () => panel.getByRole("button", { name: "More", exact: true }).scrollIntoViewIfNeeded());
    await unfoldAll(panel);
    for (const [label, name] of [["layout", "Top margin"], ["further", "Header center"], ["end", "Table name"]]) {
      await step(label, () => panel.getByLabel(name, { exact: true }).first().scrollIntoViewIfNeeded());
    }
  },
  async properties({ open, step }) {
    const page = await paper(open);
    await step("heading", async () => {
      await goTo(page, "Governing");
      await page.keyboard.press("F4");
    });
    await page.keyboard.press("F4");
    const panel = page.getByRole("region", { name: "Properties" });
    await step("nothing", () => down(page, "Introduction", 2));
    for (const [label, source] of [["formula", "Typst math"]]) {
      await step(label, async () => {
        await goTo(page, "Governing");
        await page.keyboard.press("ArrowDown");
        await page.keyboard.press("End");
        await page.keyboard.press("Control+Shift+m");
        await panel.getByLabel(source).waitFor();
      });
    }
    await step("table", async () => {
      await goTo(page, "Results");
      for (let i = 0; i < 5; i += 1) await page.keyboard.press("ArrowDown");
    });
    await step("table-low", () => panel.evaluate((box) => { for (const one of [box, ...box.querySelectorAll("*")]) one.scrollTop = 99999; }));
    await step("figure", async () => {
      answer(page, `${new URL("./samples/paper/flux.svg", import.meta.url).pathname}`);
      await goTo(page, "Conclusion");
      await page.keyboard.press("ArrowDown");
      await page.keyboard.press("End");
      await choose(page, "Insert", "insertFigure");
      await panel.getByText("figures/flux.svg").waitFor();
    });
    await step("figure-low", () => panel.evaluate((box) => { for (const one of [box, ...box.querySelectorAll("*")]) one.scrollTop = 99999; }));
    await step("citation", async () => {
      await goTo(page, "Conclusion");
      await page.keyboard.press("ArrowDown");
      await page.keyboard.press("End");
      await page.keyboard.type(" See @gi");
      await page.getByRole("listbox").waitFor();
    });
    await step("citation-panel", async () => {
      await page.keyboard.press("Enter");
      await page.keyboard.press("Shift+ArrowLeft");
      await page.waitForTimeout(400);
    });
    await step("code", async () => {
      await page.keyboard.press("ArrowRight");
      await choose(page, "Insert", "insertCode");
      await panel.getByLabel("Code", { exact: true }).waitFor();
    });
  },
  async managers({ open, step }) {
    const page = await paper(open);
    await step("notations", () => choose(page, "View", "toggleNotations"));
    const panel = page.getByRole("region", { name: "Notations" });
    await step("notation-new", () => panel.getByRole("button", { name: "New notation" }).click());
    await page.keyboard.press("Escape");
    await choose(page, "View", "toggleNotations");
    await step("bibliography", () => choose(page, "View", "toggleBibliography"));
    const entries = page.getByRole("region", { name: "Bibliography" });
    await step("bibliography-entry", () => entries.getByRole("button", { name: "Edit" }).first().click());
    await step("bibliography-low", () => entries.evaluate((box) => { for (const one of [box, ...box.querySelectorAll("*")]) one.scrollTop = 99999; }));
  },
  async windows({ open, step, shot }) {
    const page = await paper(open, undefined, { "decker.author": "Ana Lopes" });
    for (const [label, command] of [["notations", "toggleNotations"], ["bibliography", "toggleBibliography"]]) {
      const [popup] = await Promise.all([page.waitForEvent("popup"), choose(page, "View", command)]);
      await popup.setViewportSize({ width: 760, height: 640 });
      await popup.getByRole("region").first().waitFor();
      await popup.waitForTimeout(700);
      await shot(label, popup);
      const tab = popup.getByRole("tab").or(popup.getByRole("button", { name: /library/i })).last();
      if (await tab.count()) {
        await tab.click().catch(() => {});
        await shot(`${label}-library`, popup);
      }
      await popup.close();
    }
    await step("after", () => page.waitForTimeout(100));
  },
  async review({ open, step }) {
    const page = await paper(open);
    await step("empty", () => choose(page, "View", "toggleReview"));
    await step("changes", async () => {
      await choose(page, "Review", "trackChanges");
      await goTo(page, "Conclusion");
      await page.keyboard.press("ArrowDown");
      await page.keyboard.press("End");
      await page.keyboard.type(" This was not expected.");
      await page.keyboard.press("Home");
      for (let i = 0; i < 2; i += 1) await page.keyboard.press("Control+Shift+ArrowRight");
      await page.keyboard.press("Delete");
      await page.getByRole("article", { name: "Tracked change" }).first().waitFor();
    });
    await step("comment", async () => {
      await goTo(page, "Results");
      await page.keyboard.press("End");
      await page.keyboard.press("Shift+Home");
      await page.waitForTimeout(400);
      await choose(page, "Review", "addComment");
      await page.getByRole("textbox", { name: "Comment", exact: true }).fill("Should this say which series were discarded, and why?");
      await page.keyboard.press("Enter");
    });
    await step("resolved", () => page.getByRole("button", { name: "Resolve" }).click());
    await step("versions", async () => {
      await choose(page, "View", "toggleReview");
      await choose(page, "File", "toggleVersions");
      await page.keyboard.press("Control+s");
      const versions = page.getByRole("region", { name: "Versions" });
      await versions.getByPlaceholder("Description (optional)").fill("First full draft");
      await versions.getByRole("button", { name: "Save version" }).click();
      await versions.getByText("First full draft").waitFor();
    });
    await step("versions-low", () => page.getByRole("region", { name: "Sharing" }).scrollIntoViewIfNeeded());
    await step("four-panels", async () => {
      for (const one of ["toggleReview", "toggleDocument", "toggleProblems"]) await choose(page, "View", one);
    });
  },
  /** Every panel of the right side at once: the most a window ever holds (see the view "tiny"). */
  async panels({ open, step }) {
    const page = await paper(open);
    await step("six", async () => {
      for (const one of ["toggleInspector", "toggleDocument", "toggleReview", "toggleMacros", "toggleProblems"]) await choose(page, one === "toggleMacros" ? "Macros" : "View", one);
      await choose(page, "File", "toggleVersions");
    });
    await step("table", () => goTo(page, "Results"));
  },
  async spelling({ open, step }) {
    const page = await paper(open, (text) => text.replace("Their breaking supplies", "Their braeking supplies"));
    await step("squiggle", () => page.locator("[data-squiggle]").first().waitFor());
    await step("menu", async () => {
      const box = await page.locator("[data-squiggle]").first().boundingBox();
      await page.mouse.click(box.x + box.width / 2, box.y - 5, { button: "right" });
      await page.locator("[data-line=suggestion]").first().waitFor();
    });
    await page.keyboard.press("Escape");
    await step("languages", () => page.locator("[data-status=language]").click());
    await page.keyboard.press("Escape");
  },
  async macros({ open, step }) {
    const page = await paper(open);
    await step("panel", () => choose(page, "Macros", "toggleMacros"));
    await step("new", () => choose(page, "Macros", "newMacro"));
  },
  async source({ open, step }) {
    const page = await paper(open);
    await step("source", async () => {
      await choose(page, "View", "toggleSource");
      await page.getByLabel("Document source").waitFor();
      await page.waitForTimeout(400);
    });
  },
  async problems({ open, step }) {
    const page = await paper(open, (text) => text.replace("@munk1998", "@nobody2020").replace("$ {#eq:waves}", "+ nosuchthing $ {#eq:waves}"));
    await step("problems", async () => {
      await page.waitForTimeout(600);
      if (!(await page.getByRole("region", { name: "Problems" }).count())) await choose(page, "View", "toggleProblems");
    });
    await step("page", () => scroll(page, 900));
  },
  async notices({ open, step, view }) {
    const page = await paper(open);
    await step("exported", async () => {
      answer(page, `/tmp/decker-looks-${view}.docx`);
      await choose(page, "File", "exportWord");
      await page.getByText("Exported to").waitFor({ timeout: 40000 });
    });
    await step("refused", async () => {
      answer(page, "/proc/nowhere/paper.tex");
      await choose(page, "File", "exportLatex");
      await page.waitForTimeout(800);
    });
  },
  async diagnosis({ open, step }) {
    const page = await paper(open);
    await step("copied", async () => {
      await choose(page, "Help", "copyDiagnostics");
      await page.locator("[data-diagnostics]").waitFor();
    });
    await page.keyboard.press("Escape");
    await step("save", () => choose(page, "Help", "saveDiagnostics"));
    await page.keyboard.press("Escape");
    await step("debug", () => choose(page, "Help", "debugMode"));
    await step("debug-panel", async () => {
      if (!(await page.locator("[data-diagnosis=panel]").count())) await choose(page, "Help", "debugPanel");
    });
    // The mode is kept for every window of the walk: the scenes after this one do without.
    await choose(page, "Help", "debugMode");
  },
  async drawing({ open, step }) {
    const page = await paper(open);
    await step("drawing", async () => {
      await goTo(page, "Conclusion");
      await choose(page, "Insert", "insertDrawing");
      await page.locator("[data-testid=drawing] .sheet img").waitFor();
      await page.locator("[data-testid=drawing] [data-command=insertRectangle]").click();
      await page.waitForTimeout(600);
    });
  },
  async empty({ open, step, rig }) {
    const path = `/tmp/decker-looks-${Date.now()}/new`;
    await rig.call({ type: "Create", value: { path, title: "A new paper", locale: "en_GB" } });
    const page = await open(path, DOCKED);
    await step("new", () => page.waitForSelector(".sheet img"));
  },
  /** A picture with its credit, and the list of all of them. */
  async credits({ open, step }) {
    const page = await paper(open);
    await step("picture", async () => {
      await goTo(page, "Experiment");
      const figure = page.locator(".sheet img").first();
      const box = await figure.boundingBox();
      await choose(page, "View", "toggleInspector");
      await down(page, "Experiment", 4);
      for (let line = 0; line < 12 && !(await page.locator("[data-picture-credit]").count()); line += 1) {
        await page.keyboard.press("ArrowDown");
        await page.waitForTimeout(250);
      }
      if (!box) throw new Error("no page");
      await page.locator("[data-picture-credit]").waitFor();
      await page.locator("[data-picture-credit]").scrollIntoViewIfNeeded();
    });
    await step("filled", async () => {
      await page.locator("[data-picture-field=author]").fill("Ana Le Gall, Laboratoire d'océanographie physique et spatiale");
      await page.locator("[data-picture-field=author]").press("Tab");
      await page.waitForTimeout(600);
    });
    await step("list", async () => {
      await goTo(page, "Conclusion");
      await page.keyboard.press("ArrowDown");
      await choose(page, "Insert", "insertCreditList");
      await page.waitForTimeout(900);
    });
  },
  /** The table of the numbers of a chart, in a drawing. */
  async chart({ open, step }) {
    const page = await paper(open);
    await step("table", async () => {
      await goTo(page, "Conclusion");
      await choose(page, "Insert", "insertDrawing");
      const drawing = page.locator("[data-testid=drawing]");
      await drawing.locator(".sheet img").waitFor();
      await drawing.locator("[data-command=insertChart]").click();
      await page.locator("[data-chart]").waitFor();
    });
    await step("refused", async () => {
      await page.locator('[data-chart-cell="0,0"]').fill("four");
      await page.keyboard.press("Enter");
    });
  },
  /** Drawings in LaTeX code, asked about before they run. */
  async drawings({ open, step }) {
    const folder = await paperFolder((text) => `${text}\n![A drawing.](drawings/tank.pdf)\n\n![Another.](drawings/a-rather-long-name-for-a-drawing-of-the-ridge.pdf)\n`);
    await mkdir(join(folder, "drawings"));
    const code = "\\documentclass{standalone}\n\\usepackage{tikz}\n\\begin{document}\n\\tikz \\draw (0,0) -- (1,1);\n\\end{document}\n";
    for (const name of ["tank", "a-rather-long-name-for-a-drawing-of-the-ridge"]) await writeFile(join(folder, `drawings/${name}.tex`), code);
    const page = await open(folder, DOCKED);
    await page.waitForSelector(".sheet img");
    await step("question", async () => {
      answer(page, join(folder, "out"));
      await choose(page, "File", "exportLatex");
      await page.getByRole("alertdialog").waitFor();
    });
  },
  /** What the layout of a thesis asks, and what the window of one of its chapters asks before an export. */
  async thesis({ open, step }) {
    const folder = await paperFolder();
    await mkdir(join(folder, "chapters"), { recursive: true });
    await writeFile(
      join(folder, "document.md"),
      '+++\ntitle = "Tides"\n+++\n\n# Theory\n\nWe use @eq:energy here.\n\n$$ E = m c^2 $$ {#eq:energy}\n\n::: {.chapter file="chapters/tank.md"}\n:::\n',
    );
    await writeFile(join(folder, "chapters/tank.md"), '+++\nmain = "../document.md"\n+++\n\n# The tank\n\nDeep.\n');
    const page = await open(folder, DOCKED);
    await page.waitForSelector(".sheet img");
    await choose(page, "View", "toggleDocument");
    const panel = page.getByRole("region", { name: "Document" });
    await panel.getByRole("combobox", { name: /^Base layout/ }).selectOption("Thesis");
    await panel.getByLabel("Text size", { exact: true }).fill("12.5pt");
    await panel.getByRole("button", { name: "Text", exact: true }).click();
    await step("changed", () => panel.getByRole("button", { name: /^Text/ }).evaluate((fold) => fold.scrollIntoView({ block: "center" })));
    await unfoldAll(panel);
    const first = panel.locator('[data-field="running.left_header.left"]');
    await step("text-settings", () => panel.locator('[data-field="text.math_font"]').evaluate((field) => field.scrollIntoView({ block: "start" })));
    await step("headers", () => first.evaluate((field) => field.scrollIntoView({ block: "center" })));
    await step("lists", () => panel.locator('[data-field="symbols.title"]').scrollIntoViewIfNeeded());
    await page.locator("[data-pane=whole] [data-close-panel]").click();
    await step("equation-reference", async () => {
      await goTo(page, "Theory");
      await page.keyboard.press("ArrowDown");
      await page.keyboard.press("Home");
      for (let i = 0; i < 7; i += 1) await page.keyboard.press("ArrowRight");
      await page.keyboard.press("Shift+ArrowRight");
      await page.keyboard.press("F4");
    });
    await step("section-language", () => goTo(page, "The tank"));
    const chapter = await open(join(folder, "chapters/tank.md"), DOCKED);
    await chapter.waitForSelector(".sheet img");
    await step("chapter-or-whole", () => choose(chapter, "File", "exportWord"));
  },
  /** A document that came with an address to share it at. */
  async shared({ open, step, view }) {
    const folder = await paperFolder();
    for (const name of [".git/objects", ".git/refs"]) await mkdir(join(folder, name), { recursive: true });
    await writeFile(join(folder, ".git/HEAD"), "ref: refs/heads/main\n");
    await writeFile(join(folder, ".git/config"), '[remote "origin"]\n\turl = "https://git.example.org/oceanography/internal-tides-manuscript.git"\n'.replace("manuscript", `manuscript-${view}`));
    const page = await open(folder, DOCKED);
    await page.waitForSelector(".sheet img");
    await step("address", async () => {
      await choose(page, "View", "toggleVersions");
      await page.getByText("This document came with this folder or web address.").scrollIntoViewIfNeeded();
    });
    await step("agreed", () => page.getByRole("button", { name: "Use address" }).click());
  },
  /** What the window says when the file changes under it. */
  async outside({ open, step }) {
    const folder = await paperFolder();
    const file = join(folder, "document.md");
    const page = await open(folder, DOCKED);
    await page.waitForSelector(".sheet img");
    const theirs = async (words) => writeFile(file, `${await readFile(file, "utf8")}\n${words}\n`);
    await step("reloaded", async () => {
      await theirs("A sentence of Ben.");
      await page.getByText("Reloaded: the document changed on disk").waitFor();
    });
    await step("question", async () => {
      await goTo(page, "Conclusion");
      await page.keyboard.press("End");
      await page.keyboard.type(" and more");
      await theirs("Another one.");
      await page.locator("[data-question=file-changed]").waitFor();
    });
    await step("leaving", async () => {
      await page.locator("[data-answer=keep]").click();
      await choose(page, "File", "closeFile");
      await page.getByRole("alertdialog").or(page.getByRole("dialog")).first().waitFor();
    });
  },
  /** What an assistant asks and proposes. */
  async assistant({ rig, open, step }) {
    const folder = await paperFolder((text) => text.replace(/\n\+\+\+\n/, '\n\n[[proposals]]\nid = 1\nlabel = "Two columns, as the journal asks"\nauthor = "Helper"\ndate = "2026-12-25T10:00:00Z"\n\n[[proposals.changes]]\npath = ["page", "columns"]\nto = 2\n+++\n'));
    const page = await open(folder, DOCKED);
    await page.waitForSelector(".sheet img");
    await step("proposal", async () => {
      // The panel opens by itself on a proposal, or does not.
      if (!(await page.getByRole("region", { name: "Changes and comments" }).count())) await choose(page, "View", "toggleReview");
    });
    const helper = rig.assistant(folder);
    await step("line", async () => {
      await helper.ask("outline", { document: folder });
      await page.locator("[data-assistant]").waitFor();
    });
    await step("question", async () => {
      void helper.ask("export", { document: folder, format: "word", to: join(folder, "internal-tides-for-the-coauthors.docx") });
      await page.locator("[data-assistant] [data-answer=no]").waitFor();
    });
    helper.stop();
  },
  /** Undefined citations, an empty bibliography, an empty search: what the panels say with nothing in them. */
  async nothing({ open, step, rig }) {
    const path = `/tmp/decker-looks-${Date.now()}-nothing/new`;
    await rig.call({ type: "Create", value: { path, title: "A new paper", locale: "en_GB" } });
    const page = await open(path, DOCKED);
    await page.waitForSelector(".sheet img");
    await step("panels", async () => {
      for (const one of ["toggleOutline", "toggleReview", "toggleProblems", "toggleBibliography"]) await choose(page, "View", one);
    });
    await step("notations", () => choose(page, "View", "toggleNotations"));
    await step("macros", () => choose(page, "Macros", "toggleMacros"));
  },
};
