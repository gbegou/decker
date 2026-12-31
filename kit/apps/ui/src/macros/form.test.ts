import { describe, expect, test } from "vitest";
import type { MacroForm } from "../wire/MacroForm";
import { answered, started } from "./form";

const form: MacroForm = {
  title: "Draw",
  fields: [
    { label: "Tag", help: "", kind: { type: "Text", value: { value: "easy ", may_be_empty: true } } },
    { label: "Points", help: "", kind: { type: "Number", value: { value: 20, least: 0, most: null, whole: false } } },
    { label: "Open", help: "", kind: { type: "Check", value: { value: true } } },
    { label: "Copies", help: "", kind: { type: "Choice", value: { options: [{ name: "Key", about: "" }], chosen: [0], several: true } } },
    { label: "Folder", help: "", kind: { type: "Path", value: { value: "/tmp", of: "Folder" } } },
  ],
};

describe("what a macro asks", () => {
  test("the answers start as the macro proposes and go back in the order of the fields", () => {
    const typed = started(form);
    typed[1]!.number = 12.5;
    expect(answered(form, typed)).toEqual([
      { type: "Text", value: "easy" },
      { type: "Number", value: 12.5 },
      { type: "Check", value: true },
      { type: "Chosen", value: [0] },
      { type: "Text", value: "/tmp" },
    ]);
  });
});
