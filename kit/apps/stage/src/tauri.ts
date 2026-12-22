// The backend inside the app: calls go through Tauri to the Rust side of decker Stage
// (src-tauri/src/lib.rs), and file dialogs are those of the system.
//
// It is decker Write's, but for the files it asks for: a presentation is a folder with
// a `presentation.toml`, and what is imported is a PowerPoint file.

import type { Backend, Listener } from "$ui/backend/backend";
import type { Call } from "$ui/wire/Call";
import type { Push } from "$ui/wire/Push";
import type { Reply } from "$ui/wire/Reply";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { readImage, readText, writeText } from "@tauri-apps/plugin-clipboard-manager";
import { open, save } from "@tauri-apps/plugin-dialog";
import { pngOf } from "$ui/backend/clipboard";
import { exportFilter, PRESENTATION_FILE, withExtension } from "$ui/backend/files";
import { inOrder } from "$ui/backend/ordered";
import { isReportCall, SLOW_CALL } from "$ui/diagnosis/calls";

/** The backend of the app's window: Tauri's commands, events and dialogs. */
export class TauriBackend implements Backend {
  /**
   * `call` is the one command the Rust side has; the name of what is asked is inside the
   * message. Calls are sent one after the other (`inOrder`): Tauri would otherwise run
   * them at the same time, and keys typed quickly could arrive in the wrong order.
   */
  private readonly send = inOrder((call: Call) => invoke<Reply>("call", { call }), SLOW_CALL);

  call(call: Call): Promise<Reply> {
    // What reports problems gets through even when a call before it does not answer.
    return isReportCall(call) ? invoke<Reply>("call", { call }) : this.send(call);
  }

  listen(listener: Listener): () => void {
    // `listen` answers later with the function that stops it; until then, stopping
    // waits for it.
    const stop = listen<Push>("push", (event) => listener(event.payload));
    return () => void stop.then((unlisten) => unlisten());
  }

  startDocument(): Promise<string | null> {
    return invoke<string | null>("start_document");
  }

  async chooseDocument(): Promise<string | null> {
    // A presentation is one `.dks` file. The `presentation.toml` of a folder opens the folder.
    const filters = [
      { name: "decker presentation (*.dks)", extensions: ["dks"] },
      { name: "Folder of a presentation (presentation.toml)", extensions: ["toml"] },
    ];
    return open({ multiple: false, filters });
  }

  async chooseFolder(): Promise<string | null> {
    // A native box shows files or folders, not both: a folder has a box of its own.
    return open({ multiple: false, directory: true, title: "Open a folder" });
  }

  async chooseImport(): Promise<string | null> {
    return open({ multiple: false, filters: [{ name: "PowerPoint", extensions: ["pptx", "pptm"] }] });
  }

  async chooseWordFile(): Promise<string | null> {
    // decker Stage merges no Word file; the dialog is there for the interface's sake.
    return open({ multiple: false, filters: [{ name: "Word", extensions: ["docx"] }] });
  }

  copy(text: string): Promise<void> {
    return writeText(text);
  }

  pasted(): Promise<string> {
    // The plugin refuses when the clipboard holds no text (a picture): nothing to paste.
    return readText().catch(() => "");
  }

  async pastedPicture(): Promise<Blob | null> {
    // The plugin gives the pixels; it refuses when the clipboard holds no picture.
    return readImage().then(pngOf, () => null);
  }

  async chooseNewDocument(): Promise<string | null> {
    // A presentation is one file: the ending is added when the person typed none, whatever
    // the system's box does.
    const kind = PRESENTATION_FILE;
    const filters = [{ name: `${kind.label} (*.${kind.extension})`, extensions: [kind.extension] }];
    const path = await save({ title: "New presentation", defaultPath: kind.proposed, filters });
    return path ? withExtension(path, kind.extension) : null;
  }

  async chooseNewFolder(): Promise<string | null> {
    // The name the person gives is that of the folder, which decker makes.
    return save({ title: "Save as a folder", defaultPath: "Untitled" });
  }

  async choosePicture(): Promise<string | null> {
    // The kinds of pictures the typesetter reads.
    const extensions = ["png", "jpg", "jpeg", "gif", "webp", "svg", "pdf"];
    return open({ multiple: false, filters: [{ name: "Pictures", extensions }] });
  }

  async chooseVideo(): Promise<string | null> {
    // The kinds of videos a window plays, and animated pictures.
    const extensions = ["mp4", "webm", "ogv", "mov", "gif"];
    return open({ multiple: false, filters: [{ name: "Videos", extensions }] });
  }

  async choosePresentation(): Promise<string | null> {
    // One filter with all of them first: the person need not know which kind they look for.
    const kinds = [
      { name: "decker presentation (*.dks)", extensions: ["dks"] },
      { name: "decker layouts (*.dkl)", extensions: ["dkl"] },
      { name: "PowerPoint (*.pptx)", extensions: ["pptx"] },
      { name: "Folder of a presentation (presentation.toml)", extensions: ["toml"] },
    ];
    const all = { name: "Presentations and layouts", extensions: ["dks", "dkl", "pptx"] };
    return open({ multiple: false, filters: [all, ...kinds] });
  }

  async chooseTarget(proposed: string): Promise<string | null> {
    // A file of a known format (PDF, PowerPoint) has its filter and its ending.
    const { filters, extension } = exportFilter(proposed);
    const path = await save({ defaultPath: proposed, filters });
    return path && extension ? withExtension(path, extension) : path;
  }
}
