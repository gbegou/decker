// Which backend the window talks to, and how it opens the audience's window.
//
// Inside the app, Tauri puts `__TAURI_INTERNALS__` on the window: the calls go to the
// Rust side of the app, and the audience's window is a second window of the app. In a
// plain browser (development, tests) the calls go to `decker serve` over a web socket
// (its port in the address of the page, `?serve=4781`), and the audience's window is a
// second tab of the same page.
//
// Either way the audience's page has `?audience=<session>` in its address: it follows
// that session, which the presenter's window opened (see Audience.svelte).

import type { Backend } from "$ui/backend/backend";
import { PRESENTATION_FILE } from "$ui/backend/files";
import { SocketBackend } from "$ui/backend/socket";
import { TauriBackend, TauriWindows } from "./tauri";
import { BrowserWindows, type Windows } from "./windows";

/** Whether the page runs inside the app. */
const inApp = (): boolean => "__TAURI_INTERNALS__" in window;

/** The backend of this window: Tauri's in the app, a web socket in a browser. */
export function chooseBackend(): Backend {
  if (inApp()) return new TauriBackend();
  return new SocketBackend(`ws://127.0.0.1:${servePort()}`, PRESENTATION_FILE);
}

/** The port of `decker serve`, from the address of the page (`?serve=4781`). */
function servePort(): string {
  return new URLSearchParams(location.search).get("serve") ?? "4780";
}

/** How this window opens the audience's: a window of the app, or a tab of the browser. */
export function chooseWindows(): Windows {
  return inApp() ? new TauriWindows() : new BrowserWindows(servePort());
}
