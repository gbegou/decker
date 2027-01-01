// Files dropped on a window of the app where the web view does not give them to the page: Linux.
//
// Tauri tells the page where they were dropped and what they are called; the Rust side gives their bytes
// (kit/crates/decker/src/dropped.rs). They are handed to the page as the drop it would have had, so that the pages and the
// canvas have one way to take files, on every system and in a browser.

/** What Tauri tells of files over the window (`onDragDropEvent`). */
export type Dragged = { type: "drop"; paths: string[]; position: { x: number; y: number } } | { type: "enter" | "over" | "leave" };

/** Where the files come from: the window of Tauri, and the commands of the app. */
export interface DropSource {
  /** Calls `told` at each event of a drag; settles when it listens, with what stops it. */
  listen(told: (event: { payload: Dragged }) => void): Promise<() => void>;
  /** The bytes of one of the files dropped last, by its place among them. */
  take(rank: number): Promise<ArrayBuffer>;
}

/** The media types a picture needs to be drawn before it is kept: the others are known by their names. */
const TYPES: Record<string, string> = { png: "image/png", jpg: "image/jpeg", jpeg: "image/jpeg", gif: "image/gif", webp: "image/webp", svg: "image/svg+xml", pdf: "application/pdf" };

/** The files of a drop; one that cannot be read (a folder) is left out. */
async function filesOf(source: DropSource, paths: string[]): Promise<DataTransfer> {
  const held = new DataTransfer();
  for (const [rank, path] of paths.entries()) {
    const name = path.slice(path.lastIndexOf("/") + 1);
    const type = TYPES[name.slice(name.lastIndexOf(".") + 1).toLowerCase()] ?? "";
    await source.take(rank).then(
      (bytes) => held.items.add(new File([bytes], name, { type })),
      (error: unknown) => console.info("a file dropped was left:", error),
    );
  }
  return held;
}

/**
 * Hands each drop to what is under the mouse, from now on; the function given back stops it. The place Tauri gives on Linux
 * is in the pixels of the page already, whatever the scale of the screen.
 */
export function passDrops(source: DropSource): () => void {
  const listening = source.listen(({ payload }) => {
    if (payload.type !== "drop") return;
    const { x: clientX, y: clientY } = payload.position;
    // What is there now, not once the files are read.
    const target = document.elementFromPoint(clientX, clientY);
    if (!target) return;
    void filesOf(source, payload.paths).then((dataTransfer) => {
      if (dataTransfer.files.length > 0) target.dispatchEvent(new DragEvent("drop", { bubbles: true, cancelable: true, clientX, clientY, dataTransfer }));
    });
  });
  return () => void listening.then((stop) => stop()).catch(() => {});
}

/**
 * Keeps a file that is dropped beside a place for files from being opened by the web view in the place of the app. Pages and
 * canvas say by themselves that they take one.
 */
export function refuseStrayDrops(page: Window): void {
  for (const kind of ["dragover", "drop"] as const) {
    page.addEventListener(kind, (event) => {
      // Words dragged into a field are the web view's to take.
      const types = event.dataTransfer?.types ?? [];
      if (event.defaultPrevented || !(types.includes("Files") || types.includes("text/uri-list"))) return;
      event.preventDefault();
      if (kind === "dragover" && event.dataTransfer) event.dataTransfer.dropEffect = "none";
    });
  }
}
