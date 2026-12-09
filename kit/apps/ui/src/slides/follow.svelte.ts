// A presentation followed by the audience's window of decker Talk.
//
// The presenter's window opens the presentation; the audience's window does not open
// it again: it follows that window's session (`SlidesFollow`) and shows the moment the
// host pushes (`Event::Presenting`) each time the presenter moves. It asks the
// presentation whole (`SlidesModel`), for how each slide comes in and its videos, and
// again when a delta says the presentation changed. It never closes the session: that
// is the presenter's window's to do.

import type { Backend } from "../backend/backend";
import { CallFailed } from "../backend/backend";
import type { PageView } from "../wire/PageView";
import type { Presentation } from "../wire/Presentation";
import type { Presenting } from "../wire/Presenting";
import type { Push } from "../wire/Push";
import type { SessionId } from "../wire/SessionId";
import type { SlideId } from "../wire/SlideId";

export class FollowedPresentation {
  /** The presentation, whole, once it has come. */
  model = $state.raw<Presentation | null>(null);
  /** The moment to show; `null` until the presenter has shown one. */
  moment = $state.raw<Presenting | null>(null);

  /** Stops listening to the pushes. */
  private stop: () => void = () => {};
  /** The revision of the presentation the model is of; -1 before the first. */
  private revision = -1;

  private constructor(
    private backend: Backend,
    /** The number of the presenter's session. */
    readonly session: SessionId,
  ) {}

  /** Follows the session of a presentation another window opened. Throws `CallFailed` when it is not open. */
  static async follow(backend: Backend, session: SessionId): Promise<FollowedPresentation> {
    const followed = new FollowedPresentation(backend, session);
    // Pushes are heard from before the question, so that a move made meanwhile is not lost.
    followed.stop = backend.listen((push) => followed.hear(push));
    const reply = await backend.call({ type: "SlidesFollow", value: { session } });
    if (reply.type !== "Presenting") {
      followed.stop();
      throw new CallFailed(reply.type === "Failed" ? reply.value : "unexpected answer");
    }
    // A push heard while waiting is newer than the answer.
    followed.moment ??= reply.value;
    await followed.pull();
    return followed;
  }

  /** The page of a slide at a click; `null` when there is no such slide (any more). */
  async present(slide: SlideId, click: number): Promise<PageView | null> {
    const reply = await this.backend.call({ type: "SlidesPresent", value: { session: this.session, slide, click } });
    return reply.type === "SlidesPage" && reply.value ? reply.value.page : null;
  }

  /** Stops following. The session stays open for the presenter's window. */
  leave(): void {
    this.stop();
  }

  /** Takes in what the host says of the session. */
  private hear(push: Push): void {
    if (push.session !== this.session) return;
    if (push.event.type === "Presenting") this.moment = push.event.value;
    else if (push.event.type === "SlideDelta" && push.event.value.revision > this.revision) {
      // The presentation changed (its file was changed outside decker): its slides may have too.
      this.revision = push.event.value.revision;
      void this.pull();
    }
  }

  /** Asks for the presentation, whole. */
  private async pull(): Promise<void> {
    const reply = await this.backend.call({ type: "SlidesModel", value: { session: this.session } });
    if (reply.type === "SlidesModel") this.model = reply.value;
  }
}
