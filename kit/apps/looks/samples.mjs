// The documents the walk opens: a short physics paper (a folder kept in samples/paper/) and
// a talk about the same work, made in the default theme so that what is judged is what a
// person starts from. The talk is written on top of what "New presentation" makes.

import { cp, mkdtemp, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const paper = fileURLToPath(new URL("./samples/paper", import.meta.url));

/** A fresh copy of the paper; gives its folder. `change` may change its text. */
export async function paperFolder(change = (text) => text) {
  const folder = join(await mkdtemp(join(tmpdir(), "decker-looks-")), "internal-tides");
  await cp(paper, folder, { recursive: true });
  const file = join(folder, "document.md");
  await writeFile(file, change(await readFile(file, "utf8")));
  return folder;
}

/** The slides of the talk after the title slide. `[layout, placeholders, more TOML]`. */
const SLIDES = [
  { layout: "Title and content", section: "Motivation", texts: { title: ["Half of the mixing comes from the *tide*"], body1: ["- The tide flows over the relief of the ocean floor", "- It radiates internal waves in the stratified water", "-- their breaking keeps the abyss mixed @munk1998", "- How much is converted depends on the slope ratio $gamma$"] }, notes: "Start from the map of the ridge. Say that *half of the power* is still debated.\n\nThen the question: what happens at the critical slope?" },
  { layout: "Section", section: "Experiment", texts: { title: ["The experiment"], subtitle: ["A ridge that oscillates in a stratified tank"] } },
  { layout: "Title and content", section: "Experiment", half: true, texts: { title: ["A ridge oscillates in salt water"], body1: ["- 6 m long, constant $N$", "- $h(x)$ is a Gaussian ridge", "- velocity by PIV, ten periods"] }, more: `
[[slides.elements]]
type = "picture"
rect = [470.0, 150.0, 430.0, 179.0]
source = "tank.svg"
caption = "The tank, seen from the side"

[[slides.elements]]
type = "formula"
rect = [520.0, 370.0, 330.0, 90.0]
source = "sin theta = omega / N"
`, notes: "The ridge moves, not the water." },
  { layout: "Title and content", section: "Results", half: true, texts: { title: ["The flux peaks at the critical slope"], body1: ["- maximum at $gamma = 1.02 plus.minus 0.03$", "- linear theory holds up to 0.9", "- no divergence"] }, more: `
[[slides.elements]]
type = "picture"
rect = [450.0, 130.0, 450.0, 251.0]
source = "flux.svg"

[[slides.elements]]
type = "table"
rect = [57.6, 380.0, 400.0, 110.0]
header_rows = 1
size = 16.0
columns = [{ align = "Left" }, { align = "Right" }, { align = "Right" }]
rows = [["Series", "Measured", "Theory"], ["B", "3.9", "3.6"], ["C", "6.4", "6.6"]]
`, notes: "Point at the maximum." },
  { layout: "Title and content", section: "Results", texts: { title: ["What to remember"], body1: ["- Conversion is largest at the critical slope, and finite", "- The bound $2 P$ holds in every series", "- Next: two ridges, and rotation"] }, clicks: true },
];

/** One `[[slides]]` table, its placeholders put where the layout has them. */
function slide(layouts, made) {
  const layout = layouts[made.layout] ? made.layout : "Title and content";
  const places = layouts[layout];
  const lines = ["[[slides]]", `layout = "${layout}"`, `section = "${made.section}"`];
  if (made.notes) lines.push(`notes = ${JSON.stringify(made.notes)}`);
  for (const [name, paragraphs] of Object.entries(made.texts)) {
    const place = places[name] ? name : "body1";
    const rect = [...places[place]];
    if (made.half && place === "body1") rect[2] = Math.min(rect[2], 380);
    if (made.half && place === "body1") rect[3] = 230;
    lines.push("", "[[slides.elements]]", 'type = "text"', `rect = [${rect.map((side) => side.toFixed(1)).join(", ")}]`, `placeholder = "${place}"`);
    for (const paragraph of paragraphs) {
      const level = /^-+ /.exec(paragraph)?.[0].length ?? 0;
      lines.push("", "[[slides.elements.paragraphs]]", `text = ${JSON.stringify(paragraph.slice(level))}`);
      if (level) lines.push(`bullet = ${level - 2}`);
    }
    if (made.clicks && place === "body1") lines.push("", "[[slides.elements.steps]]", "opacity = 0.0", "", "[[slides.elements.steps]]", "at = 1", "opacity = 1.0", "duration = 0.3");
  }
  return lines.join("\n") + (made.more ?? "") + "\n";
}

/**
 * The rectangles of the placeholders of each layout, read from a presentation.toml. A layout
 * says only what differs: what has no place there has that of its kind in the theme.
 */
function layoutsOf(toml) {
  const layouts = {};
  const theme = {};
  let layout = null;
  let name = null;
  let table = "";
  for (const line of toml.split("\n")) {
    if (line.startsWith("[")) table = line;
    const value = /^name = "(.*)"$/.exec(line)?.[1];
    if (table === "[[layouts]]" && value) layouts[(layout = value)] = {};
    if (/^\[\[(layouts|themes)\.placeholders\]\]$/.test(table) && value) name = value;
    if (table === "[[layouts.placeholders]]" && value) layouts[layout][name] = theme[name.replace(/\d+$/, "")];
    const rect = /^rect = \[(.*)\]$/.exec(line)?.[1];
    if (table === "[[themes.placeholders]]" && rect) theme[name] = rect.split(",").map(Number);
    if (table === "[[layouts.placeholders]]" && rect) layouts[layout][name] = rect.split(",").map(Number);
  }
  return layouts;
}

/**
 * A fresh talk: `call` talks to `decker serve` (a folder is made by it, as "New presentation"
 * does), then the slides are added to its file. Gives its folder.
 */
export async function talkFolder(call) {
  const folder = join(await mkdtemp(join(tmpdir(), "decker-looks-")), "ridge-talk");
  const reply = await call({ type: "CreatePresentation", value: { path: folder, title: "Internal tides over a ridge", theme: "Plain" } });
  if (reply.type === "Failed") throw new Error(reply.value);
  for (const name of ["tank.svg", "flux.svg", "references.bib"]) await cp(join(paper, name), join(folder, name));
  const file = join(folder, "presentation.toml");
  let toml = await readFile(file, "utf8");
  const layouts = layoutsOf(toml);
  // The title block of the talk.
  toml = toml.replace(/^(title = .*)$/m, '$1\ndate = "2026-12-22"\nbibliography = ["references.bib"]');
  await writeFile(file, `${toml}\n${SLIDES.map((made) => slide(layouts, made)).join("\n")}`);
  return folder;
}
