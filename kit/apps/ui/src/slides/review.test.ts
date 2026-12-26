// Tests of what the review panel of a presentation says.

import { describe, expect, it } from "vitest";
import type { Presentation } from "../wire/Presentation";
import type { Proposal } from "../wire/Proposal";
import type { Proposed } from "../wire/Proposed";
import type { ElementFrame } from "../wire/ElementFrame";
import type { Slide } from "../wire/Slide";
import type { SlideComment } from "../wire/SlideComment";
import { aboutInWords, commentedNow, commentMarks, headline, selectionOn } from "./review";

/** A presentation of two slides, 1 and 2, the first with an element, 10. */
const model = { slides: [{ id: 1, elements: [{ id: 10, attrs: { name: "Tank" }, kind: { type: "Picture" } }] }, { id: 2, elements: [] }], layouts: [], themes: [] } as unknown as Presentation;

/** A proposal that does something. */
const proposal = (what: unknown): Proposal => ({ id: 1, label: "", author: "", date: "", what: what as Proposed });

describe("headline", () => {
  it("names the slide by its number", () => {
    expect(headline(model, proposal({ type: "Change", value: { slide: { id: 2 } } }))).toBe("Change slide 2");
    expect(headline(model, proposal({ type: "Add", value: { after: 1, slide: { id: 9 } } }))).toBe("Add slide after slide 1");
    expect(headline(model, proposal({ type: "Add", value: { after: null, slide: { id: 9 } } }))).toBe("Add slide");
    expect(headline(model, proposal({ type: "Move", value: { slide: 2, after: null } }))).toBe("Move slide 2 to the start");
  });
});

describe("comments", () => {
  const container = { type: "Slide", value: 1 } as const;
  it("are about the element chosen, else the slide", () => {
    expect(commentedNow({ type: "Elements", value: { container, elements: [10] } }, 1)).toEqual({ slide: 1, element: 10 });
    expect(commentedNow({ type: "Elements", value: { container, elements: [] } }, 1)).toEqual({ slide: 1, element: null });
  });
  it("say what they are about and lead to it", () => {
    expect(aboutInWords(model, { slide: 5, element: null })).toBe("Deleted slide");
    expect(aboutInWords(model, { slide: 1, element: 10 })).toBe("Tank, slide 1");
    expect(aboutInWords(model, { slide: 1, element: 99 })).toBe("Element, slide 1");
    expect(selectionOn(model, { slide: 1, element: 10 })).toEqual({ type: "Elements", value: { container, elements: [10] } });
    expect(selectionOn(model, { slide: 1, element: 99 })).toEqual({ type: "Elements", value: { container, elements: [] } });
    expect(selectionOn(model, { slide: 5, element: null })).toBeNull();
  });
});

describe("marks of the comments", () => {
  const slide = { id: 1 } as Slide;
  const size = { width: 960, height: 540 };
  const frames: ElementFrame[] = [10, 11].map((element) => ({ element, group: null, rect: { x: 100, y: 100, width: 200, height: 50 }, rotation: 0 }));
  const on = (element: number | null, resolved = false, about = 1) => ({ on: { slide: about, element }, comment: { id: 1, resolved } }) as SlideComment;

  it("are one for each thing commented, at its corner", () => {
    const [first, second, ...more] = commentMarks([on(10), on(10), on(11)], slide, frames, size, 0.5);
    expect(more).toEqual([]);
    expect(first).toMatchObject({ element: 10, x: 124, y: 20 });
    expect(first!.comments.length).toBe(2);
    expect(second!.x, "side by side at the same corner").toBeLessThan(first!.x);
  });

  it("are beside the slide for the slide and for what is gone, and none for what is resolved or elsewhere", () => {
    const marks = commentMarks([on(null), on(99), on(10, true), on(10, false, 2)], slide, frames, size, 1);
    expect(marks).toMatchObject([{ element: null, x: 966, y: 0 }]);
    expect(marks[0]!.comments.length).toBe(2);
  });
});
