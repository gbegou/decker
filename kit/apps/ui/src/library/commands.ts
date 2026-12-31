// The commands that open the person's libraries from a document or a presentation, the same
// in decker Write and decker Stage: one window for a library, whoever asks for it.

import type { Command } from "../commands/registry";
import type { LibraryKind } from "../wire/LibraryKind";

/** What asks for a library: a document, a presentation. */
interface Asking {
  showLibrary(kind: LibraryKind): Promise<void>;
}

export function libraryCommands(open: Asking): Command[] {
  return [
    { id: "openBibliography", run: () => void open.showLibrary("Bibliography") },
    { id: "openNotations", run: () => void open.showLibrary("Notations") },
    { id: "insertLibraryPicture", run: () => void open.showLibrary("Pictures") },
  ];
}
