// How the window of an app is asked before it closes, or before the whole app quits.
//
// The page listens to the request only while it has something to ask: once it listens, the window closes only when the
// page answers. So the page says first that it hears: one that does not is dead or stuck, and the Rust side offers to
// close its window (kit/crates/decker/src/unanswered.rs).
// The Rust side quits by asking the windows that said they hold unsaved work (kit/crates/decker/src/quitting.rs).

/** What the window can do, of Tauri. */
export interface ClosingWindow {
  /** Hears each request to close the window; gives what stops it. */
  onCloseRequested(heard: (event: { preventDefault(): void }) => Promise<void>): Promise<() => void>;
  /** Calls a command of the app. */
  invoke(command: "holds_unsaved" | "hears_close" | "stay" | "quit", values?: Record<string, unknown>): Promise<unknown>;
}

/** How long a window waits to be asked when the app quits, in milliseconds. */
const PATIENCE = 2000;

export class Closing {
  /** Tells who quits that this window is asked. */
  private asked: ((asked: boolean) => void) | null = null;
  /** What was started last: listening and stopping reach the app in the order they were asked for. */
  private last: Promise<unknown> = Promise.resolve();

  constructor(private readonly window: ClosingWindow) {}

  /** Has the window ask before it closes; `ask` says whether it may. Gives what stops it. */
  listen(ask: () => Promise<boolean>): () => void {
    const heard = async (event: { preventDefault(): void }) => {
      // Without this the app takes the page for dead, and offers to close the window itself (unanswered.rs).
      void this.window.invoke("hears_close");
      this.asked?.(true);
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

  /**
   * Quits the app: every window that holds unsaved work asks first. Gives whether this one is asked, so that the keys
   * pressed next wait for its question; `false` when the app ends, or asks another window.
   */
  quit(): Promise<boolean> {
    const asked = new Promise<boolean>((resolve) => {
      this.asked = resolve;
      setTimeout(() => resolve(false), PATIENCE);
    });
    // The app knows by then whether this window holds unsaved work.
    this.then(async () => void (await this.window.invoke("quit")));
    return asked;
  }

  /** Does this after what was started before it. */
  private then(next: () => Promise<void>): void {
    this.last = this.last.then(next, next);
  }
}
