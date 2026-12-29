// The fonts offered where a font is chosen: those decker comes with and those of the `fonts`
// folder of the document. A window shows one document, so there is one list.

import type { Backend } from "../backend/backend";
import type { SessionId } from "../wire/SessionId";

/** The names offered, for text and for formulas. Empty until they are known: the field then takes any name, as it always does. */
export const fonts = $state<{ names: string[]; math: string[] }>({ names: [], math: [] });

/** Asks which fonts there are for a session. */
export async function loadFonts(backend: Backend, session: SessionId): Promise<void> {
  const reply = await backend.call({ type: "Fonts", value: { session } });
  if (reply.type !== "Fonts") return;
  fonts.names = reply.value.text;
  fonts.math = reply.value.math;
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
export function isMissing(name: unknown, known: { names: string[]; math: string[] } = fonts): boolean {
  if (typeof name !== "string" || name.trim() === "" || known.names.length === 0) return false;
  const wanted = name.trim().toLowerCase();
  return ![...known.names, ...known.math].some((font) => font.toLowerCase() === wanted);
}
