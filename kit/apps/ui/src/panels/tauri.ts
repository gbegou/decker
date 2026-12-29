// The windows of the managers inside an app: Tauri windows made by the Rust side
// (kit/crates/decker/src/apps/panels.rs), which follow the session of the main window.
//
// Only the commands of the app are called here, so the capabilities of the windows need no
// more than they have; what is seen of the window itself (its size and place, to remember
// them) comes as events, which the windows may listen to. Each app gives it Tauri: what the
// apps share does not import it, because it runs in a browser too.

import type { Storage } from "../settings/settings";
import type { SessionId } from "../wire/SessionId";
import { setFrame, windowLabel, type Frame, type PanelRequest } from "./panels";
import type { PanelWindows } from "./windows";

/** What the page of a panel's window is told in its address: what to follow. */
function queryOf(request: PanelRequest): string {
  const query = new URLSearchParams();
  query.set("panel", request.panel);
  query.set("session", String(request.session));
  if (request.create) query.set("new", "1");
  return query.toString();
}

/** What is asked of Tauri: its commands, and what it says of the window this code runs in. */
export interface Tauri {
  invoke: (command: string, values?: Record<string, unknown>) => Promise<unknown>;
  window: () => {
    onResized: (heard: () => void) => Promise<unknown>;
    onMoved: (heard: (moved: { payload: { x: number; y: number } }) => void) => Promise<unknown>;
  };
}

/** The panels' windows in the app. */
export class TauriPanelWindows implements PanelWindows {
  constructor(private readonly tauri: Tauri) {}

  open(request: PanelRequest, title: string, size: Frame | null): void {
    void this.tauri.invoke("open_panel", {
      label: windowLabel(request.panel, request.session),
      query: queryOf(request),
      title,
      frame: size,
    });
  }

  close(panel: string, session: SessionId): void {
    void this.tauri.invoke("close_panel", { label: windowLabel(panel, session) });
  }

  closeAll(session: SessionId): void {
    void this.tauri.invoke("close_panels_of", { session });
  }

  closeSelf(): void {
    void this.tauri.invoke("close_self");
  }

  raiseSelf(): void {
    void this.tauri.invoke("raise_self");
  }

  remember(panel: string, storage: Storage): void {
    const window = this.tauri.window();
    let timer: ReturnType<typeof setTimeout> | undefined;
    let pending: Partial<Frame> = {};
    // A window being dragged says where it is many times a second: one write when it stops.
    const keep = (frame: Partial<Frame>) => {
      pending = { ...pending, ...frame };
      clearTimeout(timer);
      timer = setTimeout(() => {
        setFrame(storage, panel, pending);
        pending = {};
      }, 300);
    };
    // The page's size is in the units the Rust side makes the window with (logical pixels);
    // the position the window says is in screen pixels, which the page's scale turns into them.
    void window.onResized(() => keep({ width: globalThis.innerWidth, height: globalThis.innerHeight }));
    void window.onMoved(({ payload }) => {
      const scale = globalThis.devicePixelRatio || 1;
      keep({ x: Math.round(payload.x / scale), y: Math.round(payload.y / scale) });
    });
  }
}
