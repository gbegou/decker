// Tests of what the review panel of a presentation says.

import { describe, expect, it } from "vitest";
import type { Presentation } from "../wire/Presentation";
import type { Proposal } from "../wire/Proposal";
import type { Proposed } from "../wire/Proposed";
import { aboutInWords, commentedNow, headline, selectionOn } from "./review";

/** A presentation of two slides, 1 and 2, the first with an element, 10. */
const model = { slides: [{ id: 1, elements: [{ id: 10 }] }, { id: 2, elements: [] }] } as unknown as Presentation;

/** A proposal that does something. */
const proposal = (what: unknown): Proposal => ({ id: 1, label: "", author: "", date: "", what: what as Proposed });

describe("headline", () => {
  it("names the slide by its number", () => {
    expect(headline(model, proposal({ type: "Change", value: { slide: { id: 2 } } }))).toBe("Slide 2 changes");
    expect(headline(model, proposal({ type: "Add", value: { after: 1, slide: { id: 9 } } }))).toBe("A new slide after slide 1");
    expect(headline(model, proposal({ type: "Add", value: { after: null, slide: { id: 9 } } }))).toBe("A new slide");
    expect(headline(model, proposal({ type: "Move", value: { slide: 2, after: null } }))).toBe("Slide 2 moves to the start");
  });
});

describe("comments", () => {
  const container = { type: "Slide", value: 1 } as const;
  it("are about the element chosen, else the slide", () => {
    expect(commentedNow({ type: "Elements", value: { container, elements: [10] } }, 1)).toEqual({ slide: 1, element: 10 });
    expect(commentedNow({ type: "Elements", value: { container, elements: [] } }, 1)).toEqual({ slide: 1, element: null });
  });
  it("say what they are about and lead to it", () => {
    expect(aboutInWords(model, { slide: 5, element: null })).toBe("A slide that is gone");
    expect(selectionOn(model, { slide: 1, element: 10 })).toEqual({ type: "Elements", value: { container, elements: [10] } });
    expect(selectionOn(model, { slide: 1, element: 99 })).toEqual({ type: "Elements", value: { container, elements: [] } });
    expect(selectionOn(model, { slide: 5, element: null })).toBeNull();
  });
});
