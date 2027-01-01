// What a paste does with the clipboard: decker's own text first, then HTML, text, a picture.

import { describe, expect, it } from "vitest";
import type { ClipboardContents } from "../backend/backend";
import { hasContent, picturesIn, planPaste } from "./clipboard";

/** A clipboard with some of its parts. */
function clip(parts: Partial<ClipboardContents>): ClipboardContents {
  return { text: "", html: "", picture: null, ...parts };
}

const picture = new Blob(["x"], { type: "image/png" });

describe("planPaste", () => {
  it("reads what decker copied as source, even when HTML is beside it", () => {
    const plan = planPaste(clip({ text: "# A", html: "<h1>A</h1>" }), "# A", "auto");
    expect(plan).toEqual({ type: "input", input: { type: "Paste", value: { text: "# A", source: true } } });
  });

  it("reads the HTML of another program as blocks", () => {
    const plan = planPaste(clip({ text: "A\nB", html: "<p>A</p><p>B</p>" }), "# other", "auto");
    expect(plan).toEqual({ type: "html", html: "<p>A</p><p>B</p>" });
  });

  it("pastes text of another program as plain characters", () => {
    const plan = planPaste(clip({ text: "*a*" }), null, "auto");
    expect(plan).toEqual({ type: "input", input: { type: "Paste", value: { text: "*a*", source: false } } });
  });

  it("pastes plain text with the styles dropped when asked, whatever HTML there is", () => {
    const plan = planPaste(clip({ text: "a", html: "<b>a</b>" }), "a", "plain");
    expect(plan).toEqual({ type: "input", input: { type: "Paste", value: { text: "a", source: false } } });
  });

  it("reads the text as Markdown when asked", () => {
    const plan = planPaste(clip({ text: "*a*", html: "<p>x</p>" }), null, "source");
    expect(plan).toEqual({ type: "input", input: { type: "Paste", value: { text: "*a*", source: true } } });
  });

  it("makes a figure of a picture, also when the HTML is only its tag", () => {
    expect(planPaste(clip({ picture }), null, "auto")).toEqual({ type: "picture", picture });
    expect(planPaste(clip({ picture, html: '<img src="a.png">' }), null, "auto")).toEqual({ type: "picture", picture });
  });

  it("counts the pictures a paste leaves out, without the dots that count readers", () => {
    expect(picturesIn('<p>A <img src="https://a.test/b.png" alt=""> b</p><img width="1" height="1" src="c.gif"><!-- <img src="d.png"> -->')).toBe(1);
    expect(picturesIn('<p>A</p><img width=100 src="e.png">')).toBe(1);
  });

  it("pastes nothing from an empty clipboard", () => {
    expect(planPaste(clip({}), null, "auto")).toEqual({ type: "nothing" });
    expect(planPaste(clip({ picture }), null, "plain")).toEqual({ type: "nothing" });
  });
});

describe("hasContent", () => {
  it("is false for markup with no words", () => {
    expect(hasContent("<meta charset='utf-8'><style>p{}</style><!--x--><img src='a'><p>&nbsp;</p>")).toBe(false);
  });

  it("is true for words and for tables", () => {
    expect(hasContent("<p>hi</p>")).toBe(true);
    expect(hasContent("<table><tr><td></td></tr></table>")).toBe(true);
  });
});

const text = (words: string) => clip({ text: words });

it("a record of BibTeX and a formula of LaTeX are read as what they are, unless pasted as plain text", () => {
  const record = "@article{airy1841,\n  title = {Tides}\n}";
  expect(planPaste(text(record), null, "auto").type).toBe("entries");
  expect(planPaste(text(record), null, "plain").type).toBe("input");
  expect(planPaste(text("\\[ a = b \\]"), null, "auto").type).toBe("latex");
});

it("columns separated by tabs become a table, except in a table", () => {
  const columns = text("Depth\tSpeed\n1 < 2\t3\n");
  expect(planPaste(columns, null, "auto")).toEqual({
    type: "html",
    html: "<table><tr><td>Depth</td><td>Speed</td></tr><tr><td>1 &lt; 2</td><td>3</td></tr></table>",
  });
  expect(planPaste(columns, null, "auto", true).type).toBe("input");
  expect(planPaste(text("one\ttwo\nthree"), null, "auto").type).toBe("input");
});
