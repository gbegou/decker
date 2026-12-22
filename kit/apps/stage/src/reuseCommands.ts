// The commands of decker Stage that take from another presentation, or give to others: its
// slides, its layouts; and those that make and remove layouts and themes.

import type { Command } from "$ui/commands/registry";
import { freeName } from "$ui/slides/model";
import type { OpenPresentation } from "$ui/slides/open.svelte";
import { nothingIn } from "$ui/slides/selection";
import type { Reuse } from "$ui/slides/reuse.svelte";
import { say } from "$ui/words/words";

/** What these commands need from the window. */
export interface ReuseWindow {
  /** What is under way with other presentations. */
  reuse: Reuse;
  /** Asks for a file of layouts and makes a new presentation from it. */
  createWithLayouts: () => void;
  /** Asks where, and keeps the layouts of this presentation as a file. */
  saveLayouts: () => void;
}

/** The commands about other presentations, layouts and themes. */
export function reuseCommands(presentation: OpenPresentation, window: ReuseWindow): Command[] {
  const known = (): boolean => presentation.model !== null;
  /** The theme a new layout belongs to: that of the design shown, else the first. */
  const themeNow = (): string | null => {
    const design = presentation.design;
    const model = presentation.model;
    if (design?.type === "Theme") return design.value;
    const layout = model?.layouts.find((one) => design?.type === "Layout" && one.name === design.value);
    return layout?.theme ?? model?.themes[0]?.name ?? null;
  };
  return [
    { id: "slidesFrom", enabled: known, run: () => void window.reuse.chooseSlides() },
    { id: "newFromLayouts", run: window.createWithLayouts, everywhere: true },
    { id: "applyLayouts", enabled: known, run: () => void window.reuse.applyLayouts() },
    { id: "saveLayouts", enabled: known, run: window.saveLayouts },
    {
      id: "newLayout",
      enabled: known,
      run: () => {
        const name = freeName(presentation.model, say("design.newLayoutName"));
        presentation.run({ type: "AddLayout", value: { name, preset: "Content", theme: themeNow() } });
        presentation.select(nothingIn({ type: "Layout", value: name }));
      },
    },
    {
      id: "newTheme",
      enabled: known,
      run: () => {
        const name = freeName(presentation.model, say("design.newThemeName"));
        presentation.run({ type: "AddTheme", value: name });
        presentation.select(nothingIn({ type: "Theme", value: name }));
      },
    },
    {
      id: "deleteDesign",
      enabled: () => presentation.design !== null,
      run: () => {
        const design = presentation.design;
        if (design === null) return;
        const model = presentation.model;
        presentation.run({ type: design.type === "Theme" ? "RemoveTheme" : "RemoveLayout", value: design.value as string });
        // Another one is shown in its place, so that the person stays among the layouts.
        const layout = model?.layouts.find((one) => design.type !== "Layout" || one.name !== design.value);
        const theme = model?.themes.find((one) => design.type !== "Theme" || one.name !== design.value);
        const next = layout ? { type: "Layout" as const, value: layout.name } : theme ? { type: "Theme" as const, value: theme.name } : null;
        if (next) presentation.select(nothingIn(next));
        else if (presentation.slides[0] !== undefined) presentation.show(presentation.slides[0]);
      },
    },
  ];
}
