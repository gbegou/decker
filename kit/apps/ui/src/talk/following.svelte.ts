// What a window that follows a talk hears of it: what the audience is to see (the moment, a
// black or white screen, the pointer) and the ink drawn, as the host pushes them.
//
// The audience's window of decker Talk attaches to the presenter's session with `Follow`
// (answered with what is shown now and the ink so far), then takes in each `Presenting` and
// `Ink` pushed. When the session is closed (`Closed`) the talk is over.

import type { Backend } from "../backend/backend";
import { CallFailed } from "../backend/backend";
import type { Followed } from "../wire/Followed";
import type { Presenting } from "../wire/Presenting";
import type { Push } from "../wire/Push";
import type { SessionId } from "../wire/SessionId";
import { applied, bookOf, type InkBook } from "./ink";

export class Following {
  /** What the audience is to see; `null` until the presenter has shown something. */
  presenting = $state.raw<Presenting | null>(null);
  /** The strokes drawn so far, by place. */
  ink = $state.raw<InkBook>(new Map());
  /** Whether the session was closed: the presenter ended the talk. */
  closed = $state(false);

  /** Stops listening. */
  private stop: () => void = () => {};

  private constructor(readonly session: SessionId) {}

  /**
   * Attaches to a session another window opened. Gives what the session holds (`followed`)
   * and the talk as it is. Throws `CallFailed` when nothing is open under that number.
   */
  static async start(backend: Backend, session: SessionId): Promise<{ following: Following; followed: Followed }> {
    const following = new Following(session);
    // Pushes are heard from before the question, so that a move made meanwhile is not lost.
    const heard: Push[] = [];
    following.stop = backend.listen((push) => heard.push(push));
    const reply = await backend.call({ type: "Follow", value: { session } });
    following.stop();
    if (reply.type !== "Followed") throw new CallFailed(reply.type === "Failed" ? reply.value : "unexpected answer");
    following.presenting = reply.value.presenting;
    following.ink = bookOf(reply.value.ink);
    // What was pushed while waiting is newer than the answer.
    heard.forEach((push) => following.hear(push));
    following.stop = backend.listen((push) => following.hear(push));
    return { following, followed: reply.value };
  }

  /** Stops following. */
  leave(): void {
    this.stop();
  }

  /** Takes in what the host says of the session. */
  private hear(push: Push): void {
    if (push.session !== this.session) return;
    const event = push.event;
    if (event.type === "Presenting") this.presenting = event.value;
    else if (event.type === "Ink") this.ink = applied(this.ink, event.value);
    else if (event.type === "Closed") this.closed = true;
  }
}
