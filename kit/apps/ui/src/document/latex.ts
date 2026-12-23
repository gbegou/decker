// Formulas written in LaTeX, by habit or pasted from a paper: decker reads them and keeps its
// own way of writing (Typst's math). The reading is done on the Rust side (decker-convert);
// this file tells what is LaTeX, and asks.

import type { Backend } from "../backend/backend";
import type { LatexFormula } from "../wire/LatexFormula";

/** The environments that hold one formula. */
const ENVIRONMENTS = "equation|align|gather|multline|eqnarray|alignat|flalign|displaymath|math";

/** What surrounds a formula of LaTeX and nothing else: `$…$`, `$$…$$`, `\\(…\\)`, `\\[…\\]`, an environment. */
const WHOLE = [
  /^\$\$[^$]+\$\$$/,
  /^\$[^$]+\$$/,
  /^\\\([\s\S]+\\\)$/,
  /^\\\[[\s\S]+\\\]$/,
  new RegExp(`^\\\\begin\\{((?:${ENVIRONMENTS})\\*?)\\}[\\s\\S]*\\\\end\\{\\1\\}$`),
];

/** Whether a text pasted is one formula of LaTeX and nothing around it. */
export function isLatexFormula(text: string): boolean {
  const formula = text.trim();
  return WHOLE.some((form) => form.test(formula));
}

/**
 * Whether what is in the field of a formula is LaTeX: it has a command such as `\\frac`, or its
 * dollars. Typst's own math has no word after a backslash.
 */
export function hasLatex(source: string): boolean {
  return /\\[a-zA-Z]{2,}/.test(source) || isLatexFormula(source);
}

/** Reads a formula of LaTeX; `null` when the host could not. */
export async function readLatex(backend: Backend, latex: string): Promise<LatexFormula | null> {
  const reply = await backend.call({ type: "ReadLatexFormula", value: { latex } });
  return reply.type === "Formula" ? reply.value : null;
}
