// The files the system hands to an app that runs already.
//
// On a Mac, a file opened in the Finder comes as a message to the app, at its start or later. The
// Rust side keeps it (kit/crates/decker/src/handed.rs) and says that one waits; the window decides
// here what becomes of it. A window has one document: the first file is opened in the window when it
// shows nothing yet, and each other one in a window of its own, so nothing unsaved is ever replaced.

/** What the Rust side offers for them. */
export interface HandedFiles {
  /** Calls `told` each time a file waits; settles when it listens, with what stops it. */
  listen(told: () => void): Promise<() => void>;
  /** The files that wait, given once. */
  take(): Promise<string[]>;
  /** Opens a file in a window of its own: the app is started once more. */
  openAnother(path: string): Promise<void>;
}

/** The window that receives the files. */
export interface Receiver {
  /** The path of what the window shows; `null` when it is free. */
  shown(): string | null;
  /** Opens a file in the window, and tells the person when it cannot. */
  open(path: string): Promise<void>;
  /** Tells the person that a file could not be opened in another window. */
  failed(why: string): void;
}

/** Opens the files the system hands over, from now on; the function given back stops it. */
export function receive(handed: HandedFiles | undefined, window: Receiver): () => void {
  if (!handed) return () => {};
  const place = async (path: string) => {
    const shown = window.shown();
    if (shown === null) await window.open(path);
    // The file that is shown already: the system brought its window to the front.
    else if (shown !== path) await handed.openAnother(path);
  };
  /** One file after the other: the second must see that the first took the window. */
  let last: Promise<void> = Promise.resolve();
  const next = () => {
    last = last.then(async () => {
      for (const path of await handed.take()) await place(path);
    });
    last = last.catch((error: unknown) => window.failed(error instanceof Error ? error.message : String(error)));
  };
  const listening = handed.listen(next);
  // Those that came before the page was there.
  void listening.then(next, (error: unknown) => console.error("not listening:", error));
  return () => void listening.then((stop) => stop()).catch(() => {});
}
