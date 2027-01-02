// The pictures of the layouts and the themes of a presentation, where one is chosen or edited.
//
// They are asked for when a list of layouts shows (`look`), and again only when a layout, a theme
// or a setting changed: never for a letter typed on a slide.

import type { Backend } from "../backend/backend";
import type { PageView } from "../wire/PageView";
import type { SlidesModel } from "../wire/SlidesModel";
import type { SampleWords } from "../wire/SampleWords";
import type { SessionId } from "../wire/SessionId";
import { say } from "../words/words";
import { SlideImages } from "./pages";
import { pictureWidth } from "./width";

/**
 * How wide the tiles of a list of layouts are, in pixels of the page: both lists (LayoutChoice.svelte,
 * DesignSorter.svelte) show them about so.
 */
const TILE = 150;
/** How long a layout must be left alone before its picture is drawn again, in milliseconds. */
const PATIENCE = 250;

/** What the places of a sample slide say, in the language of the window. */
function words(): SampleWords {
  const points = [say("layouts.first"), say("layouts.second"), say("layouts.third")];
  return { title: say("placeholder.title"), subtitle: say("placeholder.subtitle"), heading: say("layouts.heading"), points };
}

/** All that the pictures depend on, as a text to compare. */
export function designKey(model: Pick<SlidesModel, "layouts" | "themes" | "settings" | "meta">): string {
  return JSON.stringify([model.layouts, model.themes, model.settings, model.meta.title]);
}

export class LayoutPictures {
  /** The page of each layout and theme, by name; one that could not be drawn is not there. */
  private pages = $state.raw<Map<string, PageView>>(new Map());
  /** The addresses of the pictures. */
  private readonly images = new SlideImages();
  /** What the pictures shown, or on their way, are of. */
  private of: string | null = null;
  private timer: ReturnType<typeof setTimeout> | undefined;

  constructor(private readonly backend: Backend, private readonly session: SessionId) {}

  /** The address of the picture of a layout or a theme; `null` while there is none. */
  address(name: string): string | null {
    const page = this.pages.get(name);
    return page ? this.images.of(name, page) : null;
  }

  /** A list of layouts shows, of this state of the presentation: its pictures are wanted. */
  look(model: SlidesModel | null): void {
    if (!model) return;
    const key = designKey(model);
    if (key === this.of) return;
    clearTimeout(this.timer);
    this.timer = setTimeout(() => void this.ask(key), this.of === null ? 0 : PATIENCE);
    this.of = key;
  }

  /** Asks for the pictures of a state, and keeps them unless another state was asked for since. */
  private async ask(key: string): Promise<void> {
    const reply = await this.backend.call({ type: "LayoutPictures", value: { session: this.session, words: words(), width: pictureWidth(TILE) } });
    if (key !== this.of) return;
    if (reply.type === "LayoutPictures") this.pages = new Map(reply.value.flatMap(({ name, page }) => (page ? [[name, page]] : [])));
    else this.of = null;
  }

  /** The presentation is closed. */
  clear(): void {
    clearTimeout(this.timer);
    this.pages = new Map();
    this.images.clear();
  }
}
