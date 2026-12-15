import { describe, expect, it } from "vitest";
import type { Presentation } from "../wire/Presentation";
import type { SlideSelection } from "../wire/SlideSelection";
import { boxOf, languageAtCaret, slideLanguageChange } from "./languageChoice";

const caret: SlideSelection = {
  type: "Text",
  value: { from: { element: 7, part: { type: "Paragraph", value: 0 }, offset: 2 }, to: { element: 7, part: { type: "Paragraph", value: 0 }, offset: 2 } },
};

const model = {
  meta: { language: "en-GB" },
  slides: [
    {
      id: 1,
      elements: [{ id: 7, attrs: { name: "", rect: { x: 0, y: 0, width: 1, height: 1 }, rotation: 0, steps: [], language: null }, kind: { type: "Typst", value: { source: "" } } }],
    },
  ],
  layouts: [],
  themes: [],
} as unknown as Presentation;

describe("the language of a presentation's texts", () => {
  it("is the words', else the box's, else the presentation's", () => {
    expect(languageAtCaret("fr", "de", "en-GB")).toBe("fr");
    expect(languageAtCaret(null, "de", "en-GB")).toBe("de");
    expect(languageAtCaret(null, null, "en-GB")).toBe("en-GB");
    expect(languageAtCaret(null, null, "")).toBe("en");
  });

  it("is set for words as a style, and only with a text selected", () => {
    expect(slideLanguageChange("selection", "fr", caret, model)).toEqual({ type: "Restyle", value: { type: "Language", value: "fr" } });
    expect(slideLanguageChange("selection", "fr", null, model)).toBeNull();
  });

  it("is set for a box as an attribute, keeping the others", () => {
    expect(boxOf(caret)).toBe(7);
    const change = slideLanguageChange("box", "fr", caret, model);
    expect(change).toMatchObject({ type: "ChangeAttrs", value: { language: "fr", rotation: 0 } });
  });

  it("is set for the presentation in its title block, never cleared", () => {
    expect(slideLanguageChange("presentation", "fr", null, model)).toMatchObject({ type: "SetMetadata", value: { language: "fr" } });
    expect(slideLanguageChange("presentation", null, null, model)).toBeNull();
  });
});
