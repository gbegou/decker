// The fonts offered where a font is chosen: those decker comes with and those of the `fonts`
// folder of the document. For formulas, also those of the computer: one that is chosen is copied into the
// folder. A window shows one document, so there is one list.

import type { Backend } from "../backend/backend";
import type { SessionId } from "../wire/SessionId";

/** The names of the fonts there are, by where they are. */
export interface Fonts {
  /** Those for text. */
  names: string[];
  /** Those for formulas that decker comes with. */
  math: string[];
  /** Those for formulas of the `fonts` folder. */
  mathFolder: string[];
  /** Those for formulas of the computer: not used as they are. */
  computer: string[];
}

/** The names offered. Empty until they are known: the field then takes any name, as it always does. */
export const fonts = $state<Fonts>({ names: [], math: [], mathFolder: [], computer: [] });

/** Asks which fonts there are for a session. */
export async function loadFonts(backend: Backend, session: SessionId): Promise<void> {
  const reply = await backend.call({ type: "Fonts", value: { session } });
  if (reply.type !== "Fonts") return;
  fonts.names = reply.value.text;
  fonts.math = reply.value.math;
  fonts.mathFolder = reply.value.math_folder;
}

/** Asks which fonts for formulas the computer has. The panel that offers them asks: the first time is long. */
export async function loadComputerFonts(backend: Backend): Promise<void> {
  const reply = await backend.call({ type: "ComputerFonts" });
  if (reply.type === "ComputerFonts") fonts.computer = reply.value;
}

/** The fonts for formulas of the computer that the document does not have. */
export function notCopied(known: Fonts = fonts): string[] {
  return known.computer.filter((name) => isMissing(name, known));
}

/**
 * Asks now, and each time the person comes back to the window: a font file may have been put in the folder of the
 * document meanwhile. Gives what stops it.
 */
export function followFonts(backend: Backend, session: SessionId): () => void {
  const ask = (): void => void loadFonts(backend, session).catch(() => {});
  ask();
  addEventListener("focus", ask);
  return () => removeEventListener("focus", ask);
}

/** Whether a field names a font that is not there: another one is used in its place. Not said before the fonts are known. */
export function isMissing(name: unknown, known: Omit<Fonts, "computer"> = fonts): boolean {
  if (typeof name !== "string" || name.trim() === "" || known.names.length === 0) return false;
  const wanted = name.trim().toLowerCase();
  return ![...known.names, ...known.math, ...known.mathFolder].some((font) => font.toLowerCase() === wanted);
}
