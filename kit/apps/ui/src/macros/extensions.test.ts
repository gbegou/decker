import { describe, expect, it } from "vitest";
import type { Extension } from "../wire/Extension";
import { inLanguage, macroOf, templatesOf } from "./extensions";

const macro = { path: "/x/a.py", file: "a.py", name: "Grid", description: "Adds a grid.", scope: "Extension", trusted: true, is_outdated: false, translated: {}, key: "Mod+Alt+G" } as const;
const exams: Extension = {
  id: "exams", name: "Exams", description: "", translated: { fr: { name: "Examens", description: "" } }, version: "1.0.0", author: "", license: "",
  scope: "Decker", folder: "/x", is_on: true, problem: null, macros: [macro], templates: [{ id: "exams/exam", name: "Exam", description: "", translated: {} }],
};

describe("extensions", () => {
  it("names things in the language shown, and in English where that is not said", () => {
    const grid = { name: "Grid", description: "Adds a grid.", translated: { fr: { name: "Grille", description: "" } } };
    expect(inLanguage(grid, "fr-CA")).toEqual({ name: "Grille", description: "Adds a grid." });
    expect(inLanguage(grid, "de").name).toBe("Grid");
  });

  it("one that is off or cannot be used adds nothing", () => {
    expect(macroOf([exams], "Mod+Alt+G")).toBe(macro);
    expect(templatesOf([exams])).toHaveLength(1);
    for (const out of [{ ...exams, is_on: false }, { ...exams, problem: "Not read." }]) {
      expect(macroOf([out], "Mod+Alt+G")).toBeUndefined();
      expect(templatesOf([out])).toEqual([]);
    }
  });
});
