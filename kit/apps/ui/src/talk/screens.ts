// Which screen shows the audience's window of decker Talk and which the presenter's view.
//
// The app lists the screens (`ScreenInfo`, from Tauri); the choice is made here, with no
// window, so that it is tested: the main screen keeps the presenter's view and the audience
// goes on another one, the largest; the person can swap them (S), and the choice is
// remembered for that set of screens (the projector of a room is found again the next time).
// With one screen there is no audience's window: the window shows what the audience sees and
// the presenter's view comes on a key (V).

/** A screen as the app describes it. */
export interface ScreenInfo {
  /** Its name as the system gives it (`\\.\DISPLAY2`, `HDMI-1`). */
  name: string;
  /** Its place and size, in pixels of the desktop. */
  x: number;
  y: number;
  width: number;
  height: number;
  /** Whether it is the system's main screen. */
  primary: boolean;
}

/** Where the two windows go: ranks among the screens; no audience's screen with only one screen. */
export interface ScreenLayout {
  presenter: number;
  audience: number | null;
}

/** What is remembered for a set of screens: the names of the two chosen. */
export interface RememberedLayout {
  presenter: string;
  audience: string;
}

/** The key a set of screens is remembered under: their names and sizes, in an order of their own. */
export function screensKey(screens: readonly ScreenInfo[]): string {
  return screens
    .map((screen) => `${screen.name}:${screen.width}x${screen.height}`)
    .sort()
    .join("|");
}

/** The usual layout: the presenter on the main screen, the audience on the largest other one. */
function usual(screens: readonly ScreenInfo[]): ScreenLayout {
  const main = Math.max(
    screens.findIndex((screen) => screen.primary),
    0,
  );
  let audience: number | null = null;
  screens.forEach((screen, rank) => {
    if (rank === main) return;
    const best = audience === null ? null : screens[audience]!;
    if (!best || screen.width * screen.height > best.width * best.height) audience = rank;
  });
  return { presenter: main, audience };
}

/** The layout for these screens: the one remembered for them, or the usual one. */
export function chooseLayout(
  screens: readonly ScreenInfo[],
  remembered: Readonly<Record<string, RememberedLayout>>,
): ScreenLayout {
  if (screens.length === 0) return { presenter: 0, audience: null };
  const kept = remembered[screensKey(screens)];
  if (kept) {
    const presenter = screens.findIndex((screen) => screen.name === kept.presenter);
    const audience = screens.findIndex((screen) => screen.name === kept.audience);
    if (presenter >= 0 && audience >= 0 && presenter !== audience) return { presenter, audience };
  }
  return usual(screens);
}

/** The layout with the two windows swapped; with one screen, unchanged. */
export function swapped(layout: ScreenLayout): ScreenLayout {
  return layout.audience === null ? layout : { presenter: layout.audience, audience: layout.presenter };
}

/** What to remember of a layout for these screens; nothing with one screen. */
export function remembering(
  screens: readonly ScreenInfo[],
  layout: ScreenLayout,
  remembered: Readonly<Record<string, RememberedLayout>>,
): Record<string, RememberedLayout> {
  const presenter = screens[layout.presenter];
  const audience = layout.audience === null ? undefined : screens[layout.audience];
  if (!presenter || !audience) return { ...remembered };
  return { ...remembered, [screensKey(screens)]: { presenter: presenter.name, audience: audience.name } };
}
