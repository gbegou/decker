import { describe, expect, it } from "vitest";
import { changeFields, changesBetween } from "./changes";

const title = { name: "title", rect: null, style: { size: 40, color: null } };
const theme = { name: "Ocean", style: { accent: "a", palette: ["b"] }, placeholders: [title, { ...title, name: "body" }] };

describe("the fields that differ", () => {
  it("says the one field changed, and nothing for no change", () => {
    const after = { ...theme, style: { ...theme.style, accent: null } };
    expect(changesBetween(theme, after)).toEqual([{ path: ["style", "accent"], value: null }]);
    expect(changeFields({ type: "Theme", value: "Ocean" }, theme, structuredClone(theme))).toBeNull();
  });

  it("finds a placeholder by its name, added, changed or taken out", () => {
    const sized = { ...title, style: { ...title.style, size: 50 } };
    const added = { ...title, name: "body2" };
    expect(changesBetween(theme, { ...theme, placeholders: [sized, added] })).toEqual([
      { path: ["placeholders", "body"], value: null },
      { path: ["placeholders", "title", "style", "size"], value: 50 },
      { path: ["placeholders", "body2"], value: added },
    ]);
  });

  it("sends a list of plain values, or a value of another kind, whole", () => {
    expect(changesBetween(theme, { ...theme, style: { ...theme.style, palette: ["b", "c"] } })).toEqual([
      { path: ["style", "palette"], value: ["b", "c"] },
    ]);
    const mask = { type: "Rounded", value: 0.1 };
    expect(changesBetween({ mask: { type: "Rectangle" } }, { mask })).toEqual([{ path: ["mask"], value: mask }]);
  });
});
