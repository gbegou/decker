// What every box over the window does with the keyboard: it takes it when it shows, keeps Tab
// inside, closes on Escape, and gives the keyboard back to what had it.
//
//   <div role="dialog" aria-label=… use:dialog={close}>

import { FOCUSABLE } from "../commands/panes";

/** A Svelte action for the element of a box. `close` is what Escape does. */
export function dialog(node: HTMLElement, close: () => void): { destroy: () => void } {
  const before = document.activeElement;
  // What is inert (a part that waits for an answer) refuses the keyboard: it would stay behind the box.
  const fields = () => [...node.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((one) => one.tabIndex >= 0 && !one.closest("[inert]"));
  node.setAttribute("aria-modal", "true");
  if (!node.hasAttribute("tabindex")) node.tabIndex = -1;
  // The first field, or what the box says is to have the keyboard first: the button that closes a text to read.
  (node.querySelector<HTMLElement>("[data-first]") ?? fields()[0] ?? node).focus();

  function keyDown(event: KeyboardEvent): void {
    // The shortcuts of the window behind are not for it.
    event.stopPropagation();
    if (event.key === "Escape") {
      event.preventDefault();
      close();
      return;
    }
    if (event.key !== "Tab") return;
    const all = fields();
    const edge = event.shiftKey ? all[0] : all.at(-1);
    if (document.activeElement !== edge && document.activeElement !== node) return;
    event.preventDefault();
    (event.shiftKey ? all.at(-1) : all[0])?.focus();
  }

  node.addEventListener("keydown", keyDown);
  return {
    destroy() {
      node.removeEventListener("keydown", keyDown);
      if (before instanceof HTMLElement && before.isConnected) before.focus();
    },
  };
}
