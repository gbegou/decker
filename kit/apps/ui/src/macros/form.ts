// The answers to what a macro asks, between the controls of the form and the host. No state here, so it is easy to test.

import type { MacroAnswer } from "../wire/MacroAnswer";
import type { MacroField } from "../wire/MacroField";
import type { MacroForm } from "../wire/MacroForm";

/** What the control of a field holds: one of these counts, as its kind says. */
export interface Typed {
  text: string;
  number: number | null;
  checked: boolean;
  chosen: number[];
}

/** What the controls hold at first: the answers that the macro proposes. */
export function started(form: MacroForm): Typed[] {
  return form.fields.map(({ kind }) => ({
    text: kind.type === "Text" || kind.type === "Path" ? kind.value.value : "",
    number: kind.type === "Number" ? kind.value.value : null,
    checked: kind.type === "Check" && kind.value.value,
    chosen: kind.type === "Choice" ? kind.value.chosen : [],
  }));
}

/** The answer of one field. */
function answer(field: MacroField, typed: Typed): MacroAnswer {
  switch (field.kind.type) {
    case "Number":
      return { type: "Number", value: typed.number ?? 0 };
    case "Check":
      return { type: "Check", value: typed.checked };
    case "Choice":
      return { type: "Chosen", value: typed.chosen };
    default:
      return { type: "Text", value: typed.text.trim() };
  }
}

/** The answers, one for each field, in their order. */
export function answered(form: MacroForm, typed: Typed[]): MacroAnswer[] {
  return form.fields.map((field, rank) => answer(field, typed[rank]!));
}
