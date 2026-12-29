// The commands of the Format menu beyond bold and italic: raised and lowered text, small
// capitals, highlight, color, links, character styles of one's own. The same in decker Write
// and decker Stage, with the same keys: each app says what its text is (`StyledText`).

import { HIGHLIGHT, openable, toggled, type FormatMode } from "../document/format";
import type { CharStyle } from "../wire/CharStyle";
import type { StyleChange } from "../wire/StyleChange";
import type { Command } from "./registry";

/** What these commands need from the window. */
export interface FormatWindow {
  /** The bar of a format that asks for a value, `null` when none shows. */
  format: FormatMode | null;
  /** Opens a web or mail address in the browser. */
  openAddress: (address: string) => void;
}

/** The text these commands act on. */
export interface StyledText {
  /** The style at the selection, as the session last told. */
  style: () => CharStyle | undefined;
  /** Whether there is a text to style now, a bare caret in one included. */
  enabled: () => boolean;
  /** Whether characters are selected, not a bare caret. */
  selected: () => boolean;
  /** Changes the style of what is selected, or of what is typed next. */
  change: (change: StyleChange) => void;
}

export function formatCommands(text: StyledText, window: FormatWindow): Command[] {
  const { style, enabled, selected, change } = text;
  return [
    {
      id: "superscript",
      enabled,
      shortcut: "Mod+Shift++",
      active: () => style()?.script === "Superscript",
      run: () => change(toggled({ type: "Script", value: "Superscript" })),
    },
    {
      id: "subscript",
      enabled,
      shortcut: "Mod+=",
      active: () => style()?.script === "Subscript",
      run: () => change(toggled({ type: "Script", value: "Subscript" })),
    },
    {
      id: "smallCaps",
      enabled,
      shortcut: "Mod+Shift+K",
      active: () => style()?.small_caps ?? false,
      run: () => change(toggled({ type: "SmallCaps", value: true })),
    },
    {
      id: "highlight",
      enabled,
      shortcut: "Mod+Shift+H",
      active: () => (style()?.highlight ?? null) !== null,
      run: () => change(toggled({ type: "Highlight", value: HIGHLIGHT })),
    },
    { id: "textColor", enabled: selected, run: () => (window.format = "color"), opens: true },
    {
      id: "link",
      shortcut: "Mod+K",
      // A link is made on selected words, and changed from anywhere inside it.
      enabled: () => selected() || (style()?.link ?? null) !== null,
      active: () => (style()?.link ?? null) !== null,
      run: () => (window.format = "link"),
      opens: true,
    },
    {
      id: "openLink",
      enabled: () => openable(style()?.link ?? "") !== null,
      run: () => {
        const target = openable(style()?.link ?? "");
        if (target) window.openAddress(target);
      },
    },
    {
      id: "removeLink",
      enabled: () => (style()?.link ?? null) !== null,
      run: () => change({ type: "Link", value: null }),
    },
    { id: "charStyle", enabled: selected, run: () => (window.format = "named") },
    {
      id: "clearCharStyle",
      enabled: () => (style()?.named ?? null) !== null,
      run: () => change({ type: "Named", value: null }),
    },
  ];
}
