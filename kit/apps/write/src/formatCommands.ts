// The commands of the Format menu beyond bold and italic: raised and lowered text,
// small capitals, highlight, colour, links, character styles of one's own.
//
// Kept apart from commands.ts so that each file stays short; `commandsOf` adds these
// to the registry with the others.

import type { Command } from "$ui/commands/registry";
import { highlightChange, openable, scriptChange, type FormatMode } from "$ui/document/format";
import type { OpenDocument } from "$ui/document/open.svelte";
import type { CharStyle } from "$ui/wire/CharStyle";

/** What these commands need from the window. */
export interface FormatWindow {
  /** The bar of a format that asks for a value, `null` when none shows. */
  format: FormatMode | null;
  /** Opens a web or mail address in the browser. */
  openAddress: (address: string) => void;
}

export function formatCommands(document: OpenDocument, window: FormatWindow): Command[] {
  const style = (): CharStyle | undefined => document.shown?.style;
  /** Whether text is selected, not a bare caret. */
  const selected = (): boolean => {
    const selection = document.shown?.selection;
    if (selection?.type !== "Text") return false;
    return JSON.stringify(selection.value.anchor) !== JSON.stringify(selection.value.focus);
  };
  return [
    {
      id: "superscript",
      shortcut: "Mod+Shift++",
      active: () => style()?.script === "Superscript",
      run: () => document.input({ type: "Style", value: scriptChange(style(), "Superscript") }),
    },
    {
      id: "subscript",
      shortcut: "Mod+=",
      active: () => style()?.script === "Subscript",
      run: () => document.input({ type: "Style", value: scriptChange(style(), "Subscript") }),
    },
    {
      id: "smallCaps",
      shortcut: "Mod+Shift+K",
      active: () => style()?.small_caps ?? false,
      run: () => document.input({ type: "Style", value: { type: "SmallCaps", value: !(style()?.small_caps ?? false) } }),
    },
    {
      id: "highlight",
      shortcut: "Mod+Shift+H",
      active: () => (style()?.highlight ?? null) !== null,
      run: () => document.input({ type: "Style", value: highlightChange(style()) }),
    },
    { id: "textColor", enabled: selected, run: () => (window.format = "color") },
    {
      id: "link",
      shortcut: "Mod+K",
      // A link is made on selected words, and changed from anywhere inside it.
      enabled: () => selected() || (style()?.link ?? null) !== null,
      active: () => (style()?.link ?? null) !== null,
      run: () => (window.format = "link"),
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
      run: () => document.input({ type: "Style", value: { type: "Link", value: null } }),
    },
    { id: "charStyle", enabled: selected, run: () => (window.format = "named") },
    {
      id: "clearCharStyle",
      enabled: () => (style()?.named ?? null) !== null,
      run: () => document.input({ type: "Style", value: { type: "Named", value: null } }),
    },
  ];
}
