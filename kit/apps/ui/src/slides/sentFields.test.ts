import { describe, expect, it } from "vitest";
import type { Presentation } from "../wire/Presentation";
import { changeFields } from "./changes";
import { findElement } from "./model";
import { type Sent, stillSent, withChanges, withSent } from "./sentFields";

/** A shape in a group, with the way its line is drawn. */
const shape = (dash: string) => ({ id: 2, attrs: { rotation: 0 }, kind: { type: "Shape", value: { stroke: { width: 4, dash } } } });
const presentation = (dash: string) =>
  ({
    slides: [{ id: 1, elements: [{ id: 3, attrs: {}, kind: { type: "Group", value: { elements: [shape(dash)] } } }] }],
    layouts: [{ name: "Title", style: { size: 20 }, elements: [], placeholders: [{ name: "title", rect: null }] }],
    themes: [],
  }) as unknown as Presentation;

const kindIn = (model: Presentation) => findElement(model, 2)?.kind;

/** What a panel sends for a line drawn otherwise. */
function sent(from: Presentation, dash: string, asks: number | null): Sent {
  const command = changeFields({ type: "Content" }, kindIn(from), kindIn(presentation(dash)));
  if (command?.type !== "ChangeFields") throw new Error("nothing is sent");
  return { ...command.value, element: 2, asks };
}

describe("the fields sent and not answered", () => {
  it("are what the panel shows, so that going back is a change too", () => {
    const held = presentation("solid");
    const dashed = withSent(held, sent(held, "dashed", 1));
    expect(kindIn(dashed)).toEqual(kindIn(presentation("dashed")));
    expect(kindIn(held)).toEqual(kindIn(presentation("solid")));
    expect(sent(dashed, "solid", 1).changes).toEqual([{ path: ["value", "stroke", "dash"], value: "solid" }]);
  });

  it("stay until a presentation asked for later comes", () => {
    const waiting = [sent(presentation("solid"), "dashed", 1), sent(presentation("dashed"), "solid", 2)];
    const early = stillSent(presentation("dashed"), waiting, 2);
    expect([kindIn(early.model), early.sent.length]).toEqual([kindIn(presentation("solid")), 1]);
    const late = stillSent(presentation("dotted"), early.sent, 3);
    expect([kindIn(late.model), late.sent.length]).toEqual([kindIn(presentation("dotted")), 0]);
  });

  it("are laid over a layout by the names of its placeholders", () => {
    const of = { type: "Layout" as const, value: "Title" };
    const changes = [{ path: ["placeholders", "title", "rect"], value: 1 }, { path: ["style", "size"], value: 30 }];
    const [layout] = withSent(presentation("solid"), { of, element: null, changes, asks: 0 }).layouts;
    expect(layout).toMatchObject({ style: { size: 30 }, placeholders: [{ name: "title", rect: 1 }] });
  });

  it("add, replace and take out the things of a list, and leave what is gone", () => {
    const list = { of: [{ name: "a", n: 1 }] };
    expect(withChanges(list, [{ path: ["of", "b"], value: { name: "b" } }]).of).toHaveLength(2);
    expect(withChanges(list, [{ path: ["of", "a"], value: null }]).of).toEqual([]);
    expect(withChanges(list, [{ path: ["of", "gone", "n"], value: 2 }])).toEqual(list);
  });
});
