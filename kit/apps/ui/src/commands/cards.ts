// The keyboard in a list of cards to answer: the changes and the comments.
//
// Accepting a change takes its card away, with the button that has the keyboard. The browser then
// gives the keyboard to nothing: the person who goes through ten changes would start from the top of
// the window each time. The card that takes the place gets it instead, on the same button.

/** What can have the keyboard in a card. */
const CONTROLS = "button:not(:disabled), input, textarea";

/** The answer a button gives (`Accept`), to find it in another card. */
const answerOf = (control: HTMLElement): string | undefined => control.dataset.decide;

/** Gives the keyboard to the card that took the place of one that went, or to what `empty` says when none is left. */
export function keepKeyboardInCards(panel: HTMLElement, empty?: () => void): { destroy(): void } {
  /** What had the keyboard last in the panel, and the rank of its card. */
  let last: HTMLElement | null = null;
  let rank = -1;
  const cards = () => [...panel.querySelectorAll<HTMLElement>("article")];

  const remember = (event: FocusEvent) => {
    last = event.target as HTMLElement;
    rank = cards().indexOf(last.closest("article") ?? panel);
  };
  // Something of the panel that goes with the keyboard sends no `focusout` in every browser, so what
  // is still there is looked at after each change.
  const watch = new MutationObserver(() => {
    if (last === null || last.isConnected) return;
    const answer = answerOf(last);
    last = null;
    if (document.activeElement !== document.body) return;
    const card = cards().at(Math.min(Math.max(rank, 0), cards().length - 1));
    const same = answer && card?.querySelector<HTMLElement>(`[data-decide="${answer}"]:not(:disabled)`);
    const next = same || (card ?? panel).querySelector<HTMLElement>(CONTROLS);
    if (next) next.focus();
    else empty?.();
  });
  panel.addEventListener("focusin", remember);
  watch.observe(panel, { childList: true, subtree: true });
  return {
    destroy() {
      watch.disconnect();
      panel.removeEventListener("focusin", remember);
    },
  };
}
