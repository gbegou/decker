// Which backend the window talks to.
//
// Inside the app, Tauri puts `__TAURI_INTERNALS__` on the window: the calls go to the
// Rust side of the app. In a plain browser (development, tests) they go to
// `decker serve` over a web socket; its port can be given in the address of the page
// (`?serve=4781`).

import type { Backend } from "$ui/backend/backend";
import { PRESENTATION_FILE } from "$ui/backend/files";
import { SocketBackend } from "$ui/backend/socket";
import { TauriBackend } from "./tauri";

/** The backend of this window: Tauri's in the app, a web socket in a browser. */
export function chooseBackend(): Backend {
  if ("__TAURI_INTERNALS__" in window) return new TauriBackend();
  const port = new URLSearchParams(location.search).get("serve") ?? "4780";
  return new SocketBackend(`ws://127.0.0.1:${port}`, PRESENTATION_FILE);
}
