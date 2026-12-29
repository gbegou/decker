// Opening, finding and closing the windows of panels, wherever the app runs.
//
// Inside an app a window is a window of the system, made by the Rust side (the Tauri form is
// in each app's `tauri.ts`); in a browser (development, tests) it is a second page. Both are
// pages of the same app with `?panel=…&session=…` in their address, which follow the
// session the main window opened (see `follow` in `session/follow.ts`).

import type { Storage } from "../settings/settings";
import type { SessionId } from "../wire/SessionId";
import { panelAddress, setFrame, type Frame, type PanelRequest } from "./panels";

/** What the apps ask of where they run, to give a panel a window. */
export interface PanelWindows {
  /**
   * Opens the window of a panel, or brings it to the front when it is open already. `size` is
   * what the person left it at, if they did; `title` names the panel and the document.
   */
  open(request: PanelRequest, title: string, size: Frame | null): void;
  /** Closes the window of a panel, if it is open. */
  close(panel: string, session: SessionId): void;
  /** Closes every panel window of a session: the document closed. */
  closeAll(session: SessionId): void;
  /** Closes the window this code runs in (a panel's window). */
  closeSelf(): void;
  /** Brings the window this code runs in to the front (the main window, when a manager asks to show the selection). */
  raiseSelf(): void;
  /** Starts remembering the size and place of the window this code runs in, as the person's choice for a panel. */
  remember(panel: string, storage: Storage): void;
}

/** The features a browser is given to open a page as a window of its own, of a size. */
export function popupFeatures(size: Frame | null): string {
  const frame = size ?? { width: 920, height: 680 };
  const place = frame.x === undefined || frame.y === undefined ? "" : `,left=${frame.x},top=${frame.y}`;
  return `popup,width=${frame.width},height=${frame.height}${place}`;
}

/** Panel windows in a browser: pages opened by the main page, by the person's click. */
export class BrowserPanelWindows implements PanelWindows {
  /** The pages opened, by the name of their window, to find them again. */
  private opened = new Map<string, WindowProxy>();

  open(request: PanelRequest, _title: string, size: Frame | null): void {
    // A page names itself (`document.title`); the title is for windows of the system, made before their page loads.
    const name = `decker-${request.panel}-${request.session}`;
    const known = this.opened.get(name);
    if (known && !known.closed) {
      // Already open: to the front, as it is (opening the address again would reload it).
      known.focus();
      return;
    }
    const address = panelAddress(location.search, location.pathname, request);
    const page = window.open(address, name, popupFeatures(size));
    if (page) this.opened.set(name, page);
  }

  close(panel: string, session: SessionId): void {
    this.opened.get(`decker-${panel}-${session}`)?.close();
  }

  closeAll(session: SessionId): void {
    for (const [name, page] of this.opened) if (name.endsWith(`-${session}`)) page.close();
  }

  closeSelf(): void {
    window.close();
  }

  raiseSelf(): void {
    window.focus();
  }

  remember(panel: string, storage: Storage): void {
    const keep = () =>
      setFrame(storage, panel, {
        width: window.innerWidth,
        height: window.innerHeight,
        x: window.screenX,
        y: window.screenY,
      });
    window.addEventListener("resize", keep);
    window.addEventListener("pagehide", keep);
  }
}
