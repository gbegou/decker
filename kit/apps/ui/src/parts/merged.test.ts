import { expect, test } from "vitest";
import { told } from "./merged";

const nothing = { conflicts: 0, same_sentence: 0, moved: [] };

test("a merge whose changes are all in the text has nothing more to say", () => {
  expect(told(nothing)).toEqual([]);
});

test("what asks for something comes first, then what moved and the files kept", () => {
  const said = told({
    conflicts: 2,
    conflict_files: ["chapters/waves.md"],
    same_sentence: 1,
    moved: ["Section 3.2 moved after Section 4.1", "The rows of Table 1 are in another order"],
    kept: ["figures/a.svg"],
  });
  expect(said).toEqual([
    "You both changed the same words in 2 places. Accept the tracked change there to take theirs, or reject it to keep yours. In: chapters/waves.md",
    "You both changed 1 sentence, in different words. Both changes are in, so read the sentence again.",
    "Section 3.2 moved after Section 4.1. The rows of Table 1 are in another order. Undo takes back everything you received.",
    "You both changed figures/a.svg. Yours stayed as it was.",
  ]);
});
