// The fonts offered where a font is chosen: those decker comes with and those of the `fonts`
// folder of the document. A window shows one document, so there is one list.

import type { Backend } from "../backend/backend";
import type { SessionId } from "../wire/SessionId";

/** The names offered. Empty until they are known: the field then takes any name, as it always does. */
export const fonts = $state<{ names: string[] }>({ names: [] });

/** Asks which fonts there are for a session. */
export async function loadFonts(backend: Backend, session: SessionId): Promise<void> {
  const reply = await backend.call({ type: "Fonts", value: { session } });
  if (reply.type === "Fonts") fonts.names = reply.value;
}
