// How the window of an app is asked before it closes, or before the whole app quits.
//
// The page listens to the request only while it has something to ask: once it listens, the window
// closes only when the page answers, and a page that does not answer must not keep its window open.
// The Rust side quits by asking the windows that said they hold unsaved work (kit/crates/decker/src/quitting.rs).

/** What the window can do, of Tauri. */
export interface ClosingWindow {
  /** Hears each request to close the window; gives what stops it. */
  onCloseRequested(heard: (event: { preventDefault(): void }) => Promise<void>): Promise<() => void>;
  /** Calls a command of the app. */
  invoke(command: "holds_unsaved" | "stay" | "quit", values?: Record<string, unknown>): Promise<unknown>;
}

export class Closing {
  /** What was started last: listening and stopping reach the app in the order they were asked for. */
  private last: Promise<unknown> = Promise.resolve();

  constructor(private readonly window: ClosingWindow) {}

  /** Has the window ask before it closes; `ask` says whether it may. Gives what stops it. */
  listen(ask: () => Promise<boolean>): () => void {
    const heard = async (event: { preventDefault(): void }) => {
      if (await ask()) return;
      event.preventDefault();
      await this.window.invoke("stay");
    };
    let stop = () => {};
    // Said once it listens: a window that quitting closes before that would ask nothing.
    this.then(async () => {
      stop = await this.window.onCloseRequested(heard);
      await this.window.invoke("holds_unsaved", { unsaved: true });
    });
    return () =>
      this.then(async () => {
        await this.window.invoke("holds_unsaved", { unsaved: false });
        stop();
      });
  }

  /** Quits the app: every window that holds unsaved work asks first. */
  quit(): void {
    void this.window.invoke("quit");
  }

  /** Does this after what was started before it. */
  private then(next: () => Promise<void>): void {
    this.last = this.last.then(next, next);
  }
}
