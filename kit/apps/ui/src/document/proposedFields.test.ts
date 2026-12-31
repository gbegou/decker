import { expect, test } from "vitest";
import { layoutInWords } from "./proposedFields";

test("the options of a layout are named as in its panel, with their values", () => {
  const said = layoutInWords([
    { path: ["base"], before: "Article", to: "JFM" },
    { path: ["page", "columns"], before: 1, to: 2 },
    { path: ["text", "justify"], before: true, to: false },
    { path: ["headings", "sizes"], before: ["14pt", "12pt", "11pt"], to: ["16pt", "12pt", "11pt"] },
    { path: ["page", "watermark"], before: "", to: "DRAFT" },
    { path: ["output", "typst_template"], before: "", to: "mine.typ" },
  ]);
  const line = (rank: number) => said[rank]!;
  expect(line(0)).toEqual({ name: "Base layout", before: { words: "Article" }, to: { words: "JFM" } });
  expect(line(1)).toEqual({ name: "Columns", before: { words: "1" }, to: { words: "2" } });
  expect(line(2).to).toEqual({ words: "off" });
  expect(line(3)).toEqual({ name: "Heading sizes", before: { words: "14pt, 12pt, 11pt" }, to: { words: "16pt, 12pt, 11pt" } });
  expect(line(4).before).toEqual({ words: "not set" });
  expect(line(5).name).toBe("output.typst_template");
});

test("a field whose name says little alone has the title of its group before it", () => {
  const changes = [{ path: ["running", "left_header", "center"], before: "", to: "Draft" }];
  expect(layoutInWords(changes)[0]!.name).toBe("Left-hand pages: Center");
});
