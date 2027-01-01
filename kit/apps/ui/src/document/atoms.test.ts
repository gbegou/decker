import { expect, test } from "vitest";
import { labelsOf } from "./atoms";

test("a field names the labels of a reference, however they are parted", () => {
  expect(labelsOf("fig:tank")).toEqual({ label: "fig:tank", more: [] });
  expect(labelsOf(" @fig:tank, fig:pump;fig:valve ")).toEqual({ label: "fig:tank", more: ["fig:pump", "fig:valve"] });
  expect(labelsOf(" , ")).toBeNull();
});
