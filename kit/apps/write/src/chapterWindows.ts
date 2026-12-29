// The windows of the chapters inside the app: Tauri windows made by the Rust side
// (kit/crates/decker/src/apps/documents.rs).

import { invoke } from "@tauri-apps/api/core";
import type { DocumentWindows } from "$ui/panels/documents";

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
