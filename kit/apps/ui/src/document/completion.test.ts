import { expect, test } from "vitest";
import { afterKey, afterTyping, nameBefore, nextChoice, typedLength } from "./completion";

test("an at sign opens the completion and the letters of a name extend it", () => {
  expect(afterTyping(null, "a")).toBeNull();
  let pending = afterTyping(null, "@");
  expect(pending).toEqual({ typed: "" });
  pending = afterTyping(pending, "f");
  pending = afterTyping(pending, "ig:é");
  expect(pending).toEqual({ typed: "fig:é" });
  expect(typedLength(pending!)).toBe(6);
});

test("a space starts another word, and a comma, a space after the at sign or a second space closes it", () => {
  expect(afterTyping({ typed: "kn" }, " ")).toEqual({ typed: "kn " });
  expect(afterTyping({ typed: "" }, " ")).toBeNull();
  expect(afterTyping({ typed: "kn " }, " ")).toBeNull();
  expect(afterTyping({ typed: "kn" }, ",")).toBeNull();
});

test("backspace takes a character back and closes on the at sign itself", () => {
  expect(afterKey({ typed: "kn" }, "Backspace")).toEqual({ typed: "k" });
  expect(afterKey({ typed: "" }, "Backspace")).toBeNull();
  expect(afterKey({ typed: "kn" }, "ArrowLeft")).toBeNull();
});

test("the arrows go round the list", () => {
  expect(nextChoice(0, "ArrowDown", 3)).toBe(1);
  expect(nextChoice(2, "ArrowDown", 3)).toBe(0);
  expect(nextChoice(0, "ArrowUp", 3)).toBe(2);
  expect(nextChoice(0, "ArrowUp", 0)).toBe(0);
});

test("the name before the caret of a formula is what a notation can complete", () => {
  expect(nameBefore("rho per", 7)).toBe("per");
  expect(nameBefore("rho per", 3)).toBe("rho");
  expect(nameBefore("x", 1)).toBe("");
  expect(nameBefore("a_re2", 5)).toBe("re2");
  expect(nameBefore("alpha + ", 8)).toBe("");
  expect(nameBefore("2 blq.th", 8)).toBe("blq.th");
  expect(nameBefore("2 blq.", 6)).toBe("blq.");
  expect(nameBefore("2.5", 3)).toBe("");
});
