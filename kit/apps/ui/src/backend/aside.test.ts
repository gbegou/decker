import { expect, test } from "vitest";
import { Macros } from "../macros/macros.svelte";
import type { Call } from "../wire/Call";
import type { Reply } from "../wire/Reply";
import { inPlace } from "./aside";
import type { Backend } from "./backend";

const DONE = { type: "Done" } as Reply;
const typed = (text: string): Call => ({ type: "Input", value: { session: 1, input: { type: "Type", value: text } } });
const python: Call = { type: "MacroInterpreter", value: { session: 1 } };

test("a key does not wait for the search of a Python, and keys keep their order", async () => {
  const sent: string[] = [];
  let answer: ((reply: Reply) => void) | undefined;
  const send = inPlace((call) => {
    sent.push(call.type === "Input" && call.value.input.type === "Type" ? call.value.input.value : call.type);
    // The search does not end before the test says so; the first key takes longer than the next.
    if (call.type === "MacroInterpreter") return new Promise((resolve) => (answer = resolve));
    return new Promise((resolve) => setTimeout(() => resolve(DONE), sent.length === 2 ? 20 : 1));
  });
  const search = send(python);
  await Promise.all([send(typed("a")), send(typed("b"))]);
  expect(sent).toEqual(["MacroInterpreter", "a", "b"]);
  answer?.(DONE);
  await search;
});

test("the macros of a document are listed at opening without looking for Python", async () => {
  const asked: string[] = [];
  const call = async (one: Call): Promise<Reply> => {
    asked.push(one.type);
    return { type: "Failed", value: "not in this test" };
  };
  const macros = new Macros({ call } as unknown as Backend, 1);
  await macros.refresh();
  expect(asked).toEqual(["MacroList"]);
  await macros.pythons.find();
  expect(asked).toEqual(["MacroList", "MacroInterpreter"]);
});
