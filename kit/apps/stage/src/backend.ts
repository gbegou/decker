// Which backend the window talks to, and how the panel of the notations gets a window of its own.
//
// Inside the app, Tauri puts `__TAURI_INTERNALS__` on the window: the calls go to the
// Rust side of the app. In a plain browser (development, tests) they go to
// `decker serve` over a web socket; its port can be given in the address of the page
// (`?serve=4781`), and the window of a panel is a second page.

import type { Backend } from "$ui/backend/backend";
import { PRESENTATION_FILE } from "$ui/backend/files";
import { SocketBackend } from "$ui/backend/socket";
import { TauriPanelWindows } from "$ui/panels/tauri";
import { BrowserPanelWindows, type PanelWindows } from "$ui/panels/windows";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { invoke } from "@tauri-apps/api/core";
import { TauriBackend } from "./tauri";

/** Whether the page runs inside the app. */
const inApp = (): boolean => "__TAURI_INTERNALS__" in window;

/** The backend of this window: Tauri's in the app, a web socket in a browser. */
export function chooseBackend(): Backend {
  if (inApp()) return new TauriBackend();
  const port = new URLSearchParams(location.search).get("serve") ?? "4780";
  return new SocketBackend(`ws://127.0.0.1:${port}`, PRESENTATION_FILE);
}

/** How the panel of the notations gets a window: one of the app, or a page of the browser. */
export function choosePanelWindows(): PanelWindows {
  return inApp() ? new TauriPanelWindows({ invoke, window: getCurrentWindow }) : new BrowserPanelWindows();
}
