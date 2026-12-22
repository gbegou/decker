// The pushes of the host inside the desktop apps: heard once, and handed on.
//
// The system's own `listen` takes effect only after a trip to the Rust side and back. A part of
// the window that stops listening and starts again (as opening a document does, once it knows
// the number of its session) would miss what is pushed meanwhile: when that was the first pages,
// the window stayed empty. So the window listens to the system once, for as long as it lives,
// and its parts come and go in a list of its own, at once.

import type { Push } from "../wire/Push";
import type { Listener } from "./backend";

export class Pushes {
  /** The parts of the window that listen now. */
  private readonly listeners = new Set<Listener>();
  /** Settled when the window hears the pushes: nothing is asked of the host before. */
  readonly heard: Promise<unknown>;

  /** `listen` starts listening to the system, and settles when it does. */
  constructor(listen: (hear: (push: Push) => void) => Promise<unknown>) {
    // When it is refused, the calls go all the same: a window that cannot hear can still save.
    this.heard = listen((push) => this.hand(push)).catch((error: unknown) => console.error("not listening:", error));
  }

  /** Listens from now on; the function given back stops it, at once too. */
  listen(listener: Listener): () => void {
    // A function of its own, so that the same listener given twice is stopped once.
    const own: Listener = (push) => listener(push);
    this.listeners.add(own);
    return () => void this.listeners.delete(own);
  }

  /** Gives a push to all who listen; one that fails does not keep it from the others. */
  private hand(push: Push): void {
    for (const listener of [...this.listeners]) {
      try {
        listener(push);
      } catch (error) {
        // Thrown again on its own, where the window's report of errors sees it.
        queueMicrotask(() => {
          throw error;
        });
      }
    }
  }
}
