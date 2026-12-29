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
