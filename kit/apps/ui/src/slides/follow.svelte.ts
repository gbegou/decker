// A presentation another window opened, as a window that follows it sees it: decker Talk's
// audience window, and Talk's presenter's window when it presents what decker Stage edits.
//
// It does not open the presentation again: the window that opened it (or Stage) keeps the
// session. It asks the presentation whole (`SlidesModel`), for the moments, how each slide
// comes in and its videos, and again when a delta says the presentation changed (an edit in
// Stage, or the file changed outside decker). It never closes the session.
//
// What is presented and drawn (the moment, the ink) is followed apart, by `talk/following.svelte.ts`:
// this class only keeps the presentation.

import { CallFailed, type Backend } from "../backend/backend";
import type { PageView } from "../wire/PageView";
import type { SlidesModel } from "../wire/SlidesModel";
import type { Push } from "../wire/Push";
import type { SessionId } from "../wire/SessionId";
import type { SlideId } from "../wire/SlideId";
import type { SlideLayers } from "../wire/SlideLayers";

export class FollowedPresentation {
  /** The presentation, whole, once it has come. */
  model = $state.raw<SlidesModel | null>(null);

  /** The edition presented; `null` for the talk. */
  presented = $state<string | null>(null);

  /** Stops listening to the pushes. */
  private stop: () => void = () => {};
  /** The revision of the presentation the model is of; -1 before the first. */
  private revision = -1;

  private constructor(
    private backend: Backend,
    /** The number of the session followed. */
    readonly session: SessionId,
  ) {}

  /**
   * Follows the presentation of a session this window attached to (`Follow` was answered):
   * asks it whole, and again whenever it changes.
   */
  static async of(backend: Backend, session: SessionId, edition: string | null): Promise<FollowedPresentation> {
    const followed = new FollowedPresentation(backend, session);
    followed.presented = edition;
    // Pushes are heard from before the question, so that a change made meanwhile is not lost.
    followed.stop = backend.listen((push) => followed.hear(push));
    await followed.pull();
    return followed;
  }

  /** Presents an edition in every window; `null` for the talk. */
  async presentEdition(edition: string | null): Promise<void> {
    const reply = await this.backend.call({ type: "SlidesPresentEdition", value: { session: this.session, edition } });
    if (reply.type === "Failed") throw new CallFailed(reply.value);
    this.presented = edition;
  }

  /** The page of a slide at a click; `null` when there is no such slide (any more). */
  async present(slide: SlideId, click: number, width?: number): Promise<PageView | null> {
    const reply = await this.backend.call({ type: "SlidesPresent", value: { session: this.session, slide, click, width } });
    return reply.type === "SlidesPage" && reply.value ? reply.value.page : null;
  }

  /** The layers of a slide with builds, to play them; `null` when it has none. */
  async layers(slide: SlideId, width?: number): Promise<SlideLayers | null> {
    const reply = await this.backend.call({ type: "SlidesLayers", value: { session: this.session, slide, width } });
    return reply.type === "SlidesLayers" ? reply.value : null;
  }

  /** Stops following. The session stays open for the window that opened it. */
  leave(): void {
    this.stop();
  }

  /** Takes in what the host says of the session. */
  private hear(push: Push): void {
    if (push.session !== this.session) return;
    if (push.event.type === "SlideDelta" && push.event.value.revision > this.revision) {
      // The presentation changed: its slides may have too.
      this.revision = push.event.value.revision;
      void this.pull();
    } else if (push.event.type === "Window" && push.event.value.type === "PresentsEdition") {
      // The same slides have other numbers: the presentation asked anew has them drawn again.
      this.presented = push.event.value.value.edition;
      void this.pull();
    }
  }

  /** Asks for the presentation, whole. */
  private async pull(): Promise<void> {
    const reply = await this.backend.call({ type: "SlidesModel", value: { session: this.session } });
    if (reply.type === "SlidesModel") this.model = reply.value;
  }
}
