// What every box over the window does with the keyboard: it takes it when it shows, keeps Tab
// inside, closes on Escape, sends its form on Enter from a list too, and gives the keyboard back to what had it.
//
//   <div role="dialog" aria-label=… use:dialog={close}>

import { FOCUSABLE } from "../commands/panes";

/** What of a box can have the keyboard. What is inert (a part that waits for an answer) refuses it: it would stay behind the box. */
const fieldsOf = (box: HTMLElement): HTMLElement[] =>
  [...box.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((one) => one.tabIndex >= 0 && !one.closest("[inert]"));

/** Keeps a press of Tab inside a box, for one that has keys of its own: call it with every key pressed in it. */
export function keepTab(box: HTMLElement, event: KeyboardEvent): void {
  if (event.key !== "Tab") return;
  const all = fieldsOf(box);
  const edge = event.shiftKey ? all[0] : all.at(-1);
  if (all.length > 0 && document.activeElement !== edge && document.activeElement !== box) return;
  event.preventDefault();
  (event.shiftKey ? all.at(-1) : all[0])?.focus();
}

/** A Svelte action for the element of a box. `close` is what Escape does. */
export function dialog(node: HTMLElement, close: () => void): { destroy: () => void } {
  const before = document.activeElement;
  node.setAttribute("aria-modal", "true");
  if (!node.hasAttribute("tabindex")) node.tabIndex = -1;
  // The first field, or what the box says is to have the keyboard first: the button that closes a text to read.
  (node.querySelector<HTMLElement>("[data-first]") ?? fieldsOf(node)[0] ?? node).focus();

  function keyDown(event: KeyboardEvent): void {
    // The shortcuts of the window behind are not for it.
    event.stopPropagation();
    if (event.key === "Escape") {
      event.preventDefault();
      close();
      return;
    }
    if (event.key === "Enter" && event.target instanceof HTMLSelectElement && !event.defaultPrevented) {
      // A list that is closed does nothing with Enter. It does what it does in the fields beside it: the main button.
      const form = event.target.form;
      if (form) {
        event.preventDefault();
        form.requestSubmit();
      }
    }
    keepTab(node, event);
  }

  node.addEventListener("keydown", keyDown);
  return {
    destroy() {
      node.removeEventListener("keydown", keyDown);
      if (before instanceof HTMLElement && before.isConnected) before.focus();
    },
  };
}
