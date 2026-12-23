import { expect, it } from "vitest";
import { slideInSource } from "./inSource";

it("finds where a slide starts in the source of a presentation", () => {
  const text = 'title = "Tides"\n\n[[slides]]\nlayout = "title"\n\n[[slides]]\nlayout = "text"\n';
  expect(text.slice(slideInSource(text, 1))).toBe('[[slides]]\nlayout = "text"\n');
  // No slide is shown, or the text has fewer: the start.
  expect(slideInSource(text, null)).toBe(0);
  expect(slideInSource(text, 7)).toBe(0);
});
