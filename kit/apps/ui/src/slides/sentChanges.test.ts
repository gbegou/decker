import { describe, expect, it } from "vitest";
import type { Presentation } from "../wire/Presentation";
import type { SlideAttrs } from "../wire/SlideAttrs";
import type { SlideCommand } from "../wire/SlideCommand";
import type { SlideParagraph } from "../wire/SlideParagraph";
import type { SlideSelection } from "../wire/SlideSelection";
import { changeFields } from "./changes";
import { paragraphChanges, slideChanges } from "./fields";
import { findElement } from "./model";
import { type Sent, stillSent, withChanges, withSent } from "./sentChanges";

/** A shape in a group, with the way its line is drawn. */
const shape = (dash: string) => ({ id: 2, attrs: { rotation: 0 }, kind: { type: "Shape", value: { stroke: { width: 4, dash } } } });
const text = { id: 4, attrs: { steps: [{ at: 1, delay: 0 }] }, kind: { type: "Text", value: { body: { paragraphs: [{ align: null }, { align: null }] } } } };
const table = { id: 5, attrs: {}, kind: { type: "Table", value: { table: { columns: [{ align: "Left", width: null }] } } } };
const presentation = (dash: string) =>
  ({
    meta: { date: "" },
    slides: [{ id: 1, attrs: { visibility: "Everywhere" }, elements: [{ id: 3, attrs: {}, kind: { type: "Group", value: { elements: [shape(dash)] } } }, text, table] }],
    layouts: [{ name: "Title", style: { size: 20 }, elements: [], placeholders: [{ name: "title", rect: null }] }],
    themes: [],
  }) as unknown as Presentation;

const on = (...elements: number[]): SlideSelection => ({ type: "Elements", value: { container: { type: "Slide", value: 1 }, elements } });
const kindIn = (model: Presentation, id = 2) => findElement(model, id)?.kind;

/** What a panel sends for a line drawn otherwise. */
function drawn(from: Presentation, dash: string, asks: number | null): Sent {
  const command = changeFields({ type: "Content" }, kindIn(from), kindIn(presentation(dash)));
  if (!command) throw new Error("nothing is sent");
  return { command, selection: on(2), asks };
}

/** The presentation with one command laid over it. */
function after(command: SlideCommand, selection: SlideSelection): Presentation {
  const laid = withSent(presentation("solid"), { command, selection, asks: 0 });
  if (!laid) throw new Error("nothing is laid");
  return laid;
}

describe("what was sent and not answered", () => {
  it("is what the panel shows, so that going back is a change too", () => {
    const held = presentation("solid");
    const dashed = withSent(held, drawn(held, "dashed", 1))!;
    expect(kindIn(dashed)).toEqual(kindIn(presentation("dashed")));
    expect(kindIn(held)).toEqual(kindIn(presentation("solid")));
    expect(drawn(dashed, "solid", 1).command).toMatchObject({ value: { changes: [{ path: ["value", "stroke", "dash"], value: "solid" }] } });
  });

  it("stays until a presentation asked for later comes", () => {
    const waiting = [drawn(presentation("solid"), "dashed", 1), drawn(presentation("dashed"), "solid", 2)];
    const early = stillSent(presentation("dashed"), waiting, 2);
    expect([kindIn(early.model), early.sent.length]).toEqual([kindIn(presentation("solid")), 1]);
    const late = stillSent(presentation("dotted"), early.sent, 3);
    expect([kindIn(late.model), late.sent.length]).toEqual([kindIn(presentation("dotted")), 0]);
  });

  it("is laid over a layout by the names of its placeholders", () => {
    const of = { type: "Layout" as const, value: "Title" };
    const changes = [{ path: ["placeholders", "title", "rect"], value: 1 }, { path: ["style", "size"], value: 30 }];
    const [layout] = after({ type: "ChangeFields", value: { of, changes } }, on()).layouts;
    expect(layout).toMatchObject({ style: { size: 30 }, placeholders: [{ name: "title", rect: 1 }] });
  });

  it("is laid over the slide, so that a talk's slide can be shown everywhere again", () => {
    const talk = after({ type: "ChangeSlides", value: { type: "Visibility", value: "TalkOnly" } }, on());
    const attrs = talk.slides[0]!.attrs;
    expect(attrs.visibility).toBe("TalkOnly");
    expect(slideChanges(attrs, { ...attrs, visibility: "Everywhere" } as SlideAttrs)).toHaveLength(1);
  });

  it("is laid over the paragraphs selected, and over all of them when the element is", () => {
    const command: SlideCommand = { type: "FormatParagraphs", value: { type: "Align", value: "Center" } };
    const place = { element: 4, part: { type: "Paragraph" as const, value: 1 }, offset: 0 };
    const paragraphs = (model: Presentation) => (kindIn(model, 4) as { value: { body: { paragraphs: SlideParagraph[] } } }).value.body.paragraphs;
    const one = paragraphs(after(command, { type: "Text", value: { from: place, to: place } }));
    expect(one.map((paragraph) => paragraph.align)).toEqual([null, "Center"]);
    expect(paragraphs(after(command, on(4))).map((paragraph) => paragraph.align)).toEqual(["Center", "Center"]);
    expect(paragraphChanges(one[1]!, { ...one[1]!, align: null })).toEqual([{ type: "Align", value: null }]);
  });

  it("is laid over what a panel sends whole: a column, a build, the title block", () => {
    const column = { align: "Left" as const, width: 0.4 };
    expect(kindIn(after({ type: "SetColumn", value: { column: 0, to: column } }, on(5)), 5)).toMatchObject({ value: { table: { columns: [column] } } });
    const step = { at: 2, delay: 1 } as never;
    expect(findElement(after({ type: "ChangeStep", value: { index: 0, step } }, on(4)), 4)?.attrs.steps).toEqual([step]);
    const meta = { date: "May" } as never;
    expect(after({ type: "SetMetadata", value: meta }, on()).meta).toBe(meta);
    expect(withSent(presentation("solid"), { command: { type: "Delete" }, selection: on(4), asks: 0 })).toBeNull();
  });

  it("adds, replaces and takes out the things of a list, and leaves what is gone", () => {
    const list = { of: [{ name: "a", n: 1 }] };
    expect(withChanges(list, [{ path: ["of", "b"], value: { name: "b" } }]).of).toHaveLength(2);
    expect(withChanges(list, [{ path: ["of", "a"], value: null }]).of).toEqual([]);
    expect(withChanges(list, [{ path: ["of", "gone", "n"], value: 2 }])).toEqual(list);
  });
});
