import { expect, test } from "vitest";
import { told } from "./merged";

const nothing = { to_review: 0, conflicts: 0, same_sentence: 0, moved: [] };

test("a merge says how many changes wait, or that all is in the text", () => {
  expect(told(nothing)).toEqual(["It's all in the text already. There is nothing to accept or reject."]);
  expect(told({ ...nothing, to_review: 1 })).toEqual(["1 tracked change waits for you. Accept or reject it under Review ▸ Changes and comments."]);
});

test("what asks for something comes first, then the new names and what moved", () => {
  const said = told({
    to_review: 3,
    conflicts: 2,
    conflict_files: ["chapters/waves.md"],
    same_sentence: 1,
    moved: ["Section 3.2 moved after Section 4.1", "The rows of Table 1 are in another order"],
    differences: 1,
    told_apart: [["roe2001", "roe2001shock"]],
  });
  expect(said).toEqual([
    "3 tracked changes wait for you. Accept or reject them under Review ▸ Changes and comments.",
    "You both changed the same words in 2 places. Accept the tracked change there to take theirs, or reject it to keep yours. In: chapters/waves.md",
    "You both changed 1 thing outside the text. Yours stayed: choose which to keep under Review ▸ Changes and comments.",
    "You both used the name roe2001, for two different things. The one you received is now roe2001shock.",
    "You both changed 1 sentence, in different words. Both changes are in, so read the sentence again.",
    "Section 3.2 moved after Section 4.1. The rows of Table 1 are in another order. Undo takes back everything you received.",
  ]);
});
