// Tests of saying once what is said many times.

import { expect, it } from "vitest";
import { counted } from "./counted";

it("counts what is said again and keeps the order", () => {
  expect(counted(["b", "a", "b"])).toEqual([
    { text: "b", times: 2 },
    { text: "a", times: 1 },
  ]);
  expect(counted([])).toEqual([]);
});
