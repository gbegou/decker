// The windows of the managers inside the app: Tauri windows made by the Rust side
// (kit/crates/decker/src/apps/panels.rs), which follow the session of the main window.
//
// Only the commands of the app are called here, so the capabilities of the windows need no
// more than they have; what is seen of the window itself (its size and place, to remember
// them) comes as events, which the windows may listen to.

import { getCurrentWindow } from "@tauri-apps/api/window";
import { invoke } from "@tauri-apps/api/core";
import { setFrame, windowLabel, type Frame, type PanelRequest } from "$ui/panels/panels";
import type { DocumentWindows } from "$ui/panels/documents";
import type { PanelWindows } from "$ui/panels/windows";
import type { Storage } from "$ui/settings/settings";
import type { SessionId } from "$ui/wire/SessionId";

/** The windows of the chapters, in the app: see kit/crates/decker/src/apps/documents.rs. */
export class TauriDocumentWindows implements DocumentWindows {
  open(path: string): Promise<void> {
    return invoke("open_window", { path });
  }

  show(path: string): Promise<boolean> {
    return invoke<boolean>("show_window", { path });
  }

  closeThis(): Promise<void> {
    return invoke("close_self");
  }
}

/** What the page of a panel's window is told in its address: what to follow. */
function queryOf(request: PanelRequest): string {
  const query = new URLSearchParams();
  query.set("panel", request.panel);
  query.set("session", String(request.session));
  if (request.create) query.set("new", "1");
  return query.toString();
}

/** The panels' windows in the app. */
export class TauriPanelWindows implements PanelWindows {
  open(request: PanelRequest, title: string, size: Frame | null): void {
    void invoke("open_panel", {
      label: windowLabel(request.panel, request.session),
      query: queryOf(request),
      title,
      frame: size,
    });
  }

  close(panel: string, session: SessionId): void {
    void invoke("close_panel", { label: windowLabel(panel, session) });
  }

  closeAll(session: SessionId): void {
    void invoke("close_panels_of", { session });
  }

  closeSelf(): void {
    void invoke("close_self");
  }

  raiseSelf(): void {
    void invoke("raise_self");
  }

  remember(panel: string, storage: Storage): void {
    const window = getCurrentWindow();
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
