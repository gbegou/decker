import { describe, expect, it } from "vitest";
import { blocksOf, firstWords, formulasOf, piecesOf } from "./summary";

describe("a summary", () => {
  it("has paragraphs, lists and headings", () => {
    const blocks = blocksOf("**For you**: the bore\nkeeps its height.\n\n## Points\n\n- one\n  goes on\n- two\n\nAfter.");
    expect(blocks.map((block) => block.type)).toEqual(["paragraph", "heading", "list", "paragraph"]);
    expect(blocks[2]).toEqual({ type: "list", ordered: false, items: [[{ type: "text", text: "one goes on" }], [{ type: "text", text: "two" }]] });
  });

  it("has formulas and citations, and leaves addresses alone", () => {
    expect(piecesOf("As $h_2 / h_1$ in [@poe:2, p. 3; @roe] or @roe. Ask a@b.org.")).toEqual([
      { type: "text", text: "As " },
      { type: "math", source: "h_2 / h_1" },
      { type: "text", text: " in " },
      { type: "cite", keys: ["poe:2", "roe"], text: "@poe:2, p. 3; @roe" },
      { type: "text", text: " or " },
      { type: "cite", keys: ["roe"], text: "@roe" },
      { type: "text", text: ". Ask a@b.org." },
    ]);
  });

  it("loses nothing it does not read", () => {
    for (const text of ["2 * 3 * 4", "snake_case_name", "a ` b", "costs 5 $", "[not cited]", "**open"]) {
      expect(piecesOf(text)).toEqual([{ type: "text", text }]);
    }
  });

  it("gives its formulas once and its first words", () => {
    const text = "# Title\n\nWith $x$ and $x$ and **y**.";
    expect(formulasOf(blocksOf(text))).toEqual(["x"]);
    expect(firstWords(text)).toBe("With x and x and y.");
    expect(firstWords("abcdef", 3)).toBe("abc…");
    expect(firstWords("")).toBe("");
  });
});
