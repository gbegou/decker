// Where decker Talk's two windows go: the presenter's view on one screen, the audience's
// window on another, as chosen by `chooseLayout` (ui/src/talk/screens.ts, with its tests) and
// remembered for that set of screens. With one screen the window shows what the audience
// sees, and the presenter's view comes on a key (V).
//
// In a browser the screens are not known: the audience's window is a tab the person moves
// themself, and the presenter's view shows.

import { chooseLayout, remembering, swapped, type RememberedLayout, type ScreenInfo, type ScreenLayout } from "$ui/talk/screens";
import type { SessionId } from "$ui/wire/SessionId";
import type { Windows } from "./windows";

/** The storage key of the layouts remembered, by set of screens. */
const KEY = "decker.talk.screens";

/** The layouts remembered; none when the storage cannot be read. */
function rememberedLayouts(): Record<string, RememberedLayout> {
  try {
    const kept: unknown = JSON.parse(localStorage.getItem(KEY) ?? "{}");
    return kept && typeof kept === "object" ? (kept as Record<string, RememberedLayout>) : {};
  } catch {
    return {};
  }
}

export class Screens {
  /** The screens of the computer; empty when they are not known (a browser). */
  list = $state.raw<ScreenInfo[]>([]);
  /** Which screen each window goes on. */
  layout = $state.raw<ScreenLayout>({ presenter: 0, audience: null });

  constructor(private readonly windows: Windows) {}

  /** Whether there is only one screen, so no audience's window of its own. */
  get oneScreen(): boolean {
    return this.list.length === 1;
  }

  /** The screen chosen for the audience, if any. */
  get audience(): ScreenInfo | null {
    return this.layout.audience === null ? null : (this.list[this.layout.audience] ?? null);
  }

  /** Asks the screens and chooses where each window goes. */
  async load(): Promise<void> {
    this.list = await this.windows.screens();
    this.layout = chooseLayout(this.list, rememberedLayouts());
  }

  /** Puts the presenter's window on its screen and opens the audience's on its own. */
  place(session: SessionId, folder: string): void {
    const presenter = this.list[this.layout.presenter];
    if (presenter) this.windows.placePresenter(presenter, this.audience !== null || this.oneScreen);
    if (!this.oneScreen) this.windows.openAudience(session, folder, this.audience);
  }

  /** Swaps the two windows, and remembers it for these screens. Gives whether they moved. */
  swap(session: SessionId, folder: string): boolean {
    if (this.audience === null) return false;
    this.layout = swapped(this.layout);
    try {
      localStorage.setItem(KEY, JSON.stringify(remembering(this.list, this.layout, rememberedLayouts())));
    } catch {
      // Not remembered: the swap holds for this talk.
    }
    this.place(session, folder);
    return true;
  }
}
