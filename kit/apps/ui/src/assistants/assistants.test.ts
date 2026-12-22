// Tests of what a window keeps of the news about assistants.

import { describe, expect, it } from "vitest";
import type { AssistantState } from "../wire/AssistantState";
import { after } from "./assistants.svelte";

/** An assistant that is idle. */
const idle = (id: string, last = ""): AssistantState => ({ id, name: "Helper", standing: "Idle", last, question: null });

describe("after", () => {
  it("adds one that comes and keeps each in its place", () => {
    const both = after(after([], idle("a")), idle("b"));
    expect(after(both, idle("a", "Split a slide")).map((one) => [one.id, one.last])).toEqual([
      ["a", "Split a slide"],
      ["b", ""],
    ]);
  });
  it("forgets one whose program ended", () => {
    expect(after([idle("a"), idle("b")], { ...idle("a"), standing: "Gone" })).toEqual([idle("b")]);
  });
});
