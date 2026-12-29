// Which backend the window talks to, and how the managers get windows of their own.
//
// Inside the app, Tauri puts `__TAURI_INTERNALS__` on the window: the calls go to the
// Rust side of the app, and a manager's window is a window of the app. In a plain browser
// (development, tests) the calls go to `decker serve` over a web socket (its port can be
// given in the address of the page, `?serve=4781`) and a manager's window is a second page.

import type { Backend } from "$ui/backend/backend";
import { SocketBackend } from "$ui/backend/socket";
import { BrowserPanelWindows, type PanelWindows } from "$ui/panels/windows";
import { BrowserDocumentWindows, type DocumentWindows } from "$ui/panels/documents";
import { TauriPanelWindows } from "$ui/panels/tauri";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { invoke } from "@tauri-apps/api/core";
import { TauriDocumentWindows } from "./chapterWindows";
import { TauriBackend } from "./tauri";

/** Whether the page runs inside the app. */
const inApp = (): boolean => "__TAURI_INTERNALS__" in window;

export function chooseBackend(): Backend {
  if (inApp()) return new TauriBackend();
  const port = new URLSearchParams(location.search).get("serve") ?? "4780";
  return new SocketBackend(`ws://127.0.0.1:${port}`);
}

/** How chapters get windows. */
export function chooseDocumentWindows(): DocumentWindows {
  return inApp() ? new TauriDocumentWindows() : new BrowserDocumentWindows();
}

/** How the managers get windows: windows of the app, or pages of the browser. */
export function choosePanelWindows(): PanelWindows {
  return inApp() ? new TauriPanelWindows({ invoke, window: getCurrentWindow }) : new BrowserPanelWindows();
}
