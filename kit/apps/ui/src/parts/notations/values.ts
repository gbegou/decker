// What is typed in the form of a named value, read as the file has it (see `Values.svelte`).

/** What is wrong with a name: its form, or that another value has it; `null` when it is good. */
export function valueProblem(name: string, taken: string[]): "form" | "taken" | null {
  if (!/^[A-Za-z][A-Za-z0-9]*$/.test(name)) return "form";
  return taken.includes(name) ? "taken" : null;
}

/** The number typed, with a point or a comma for its decimals; the word itself when it is no number. */
export function amountOf(typed: string): number | string {
  const word = typed.trim();
  const number = /^[-+−]?(\d+([.,]\d*)?|[.,]\d+)(e[-+]?\d+)?$/i.test(word) ? Number(word.replace(",", ".").replace("−", "-")) : NaN;
  return Number.isFinite(number) ? number : word;
}

/** What is computed when the field starts with an equals sign, `= pi * D1^2 / 4`; empty for a number or a word. */
export function computeOf(typed: string): string {
  const after = /^\s*=(.*)$/s.exec(typed);
  return after?.[1]?.trim() ?? "";
}

/** The name a list has for a file of values: `B` for `values-B.toml`, `null` for `values.toml`. */
export function variantOf(file: string): string | null {
  return /^values-?(.+)\.toml$/.exec(file)?.[1] ?? null;
}
