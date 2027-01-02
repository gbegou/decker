// The keys pressed in the audience's window, done by the presenter's.
//
// The system gives the keyboard to one window, often the one that opened last, and a speaker looks at the slides.
// So the audience's window passes each key to the presenter's through the session they both show, as it passes
// everything else, and the presenter's window does as if the key were its own.

import type { Backend } from "$ui/backend/backend";
import type { SessionId } from "$ui/wire/SessionId";
import type { TalkKey } from "$ui/wire/TalkKey";

/** Passes a key of the audience's window to the presenter's. */
export function passKey(backend: Backend, session: SessionId, event: KeyboardEvent): void {
  const { key, repeat, ctrlKey: ctrl, metaKey: meta, shiftKey: shift, altKey: alt } = event;
  // The browser scrolls and searches with some keys; its own shortcuts (Ctrl+W, F11) stay its own.
  if (!ctrl && !meta && !alt && !/^F\d+$/.test(key)) event.preventDefault();
  const value: TalkKey = { key, released: event.type === "keyup", repeat, ctrl, meta, shift, alt };
  void backend.call({ type: "Tell", value: { session, request: { type: "TalkKey", value } } });
}

/** Hears the keys passed to the presenter's window. Gives what stops it. */
export function hearPassedKeys(backend: Backend, session: SessionId): () => void {
  return backend.listen((push) => {
    if (push.session !== session || push.event.type !== "Window" || push.event.value.type !== "TalkKey") return;
    pressHere(push.event.value.value);
  });
}

/**
 * Presses a key in this window. A box over the view (the overview, the keys) has it, as it has the keyboard. Else it is
 * pressed on the page itself, for the talk: a note being written does not take the arrows of who looks at the slides.
 */
function pressHere({ key, released, repeat, ctrl, meta, shift, alt }: TalkKey): void {
  const at = document.activeElement;
  const target = at?.closest("[role=dialog], [role=menu], [role=listbox]") ? at : document.body;
  const held = { ctrlKey: ctrl, metaKey: meta, shiftKey: shift, altKey: alt };
  const event = new KeyboardEvent(released ? "keyup" : "keydown", { key, repeat, ...held, bubbles: true, cancelable: true });
  const taken = !target.dispatchEvent(event);
  // A page's own event presses no button: Enter on a slide of the overview does here what the browser would.
  if (!taken && !released && (key === "Enter" || key === " ") && target instanceof HTMLButtonElement) target.click();
}
