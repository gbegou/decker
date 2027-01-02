// The names of the keys, where the web view has them wrong.
//
// Every part of the window reads `event.key`: "Tab", "ArrowLeft", "a". The web view of Linux does not know some of
// the names the system gives, and calls these keys "Unidentified". With Shift, Tab is one of them: the system names
// it apart (`ISO_Left_Tab`). Nothing then takes the key for Tab, and the web view does its own thing with it: the
// keyboard goes to another field. The key of the keyboard (`event.code`) is known all the same, and tells its name.
//
// Of some sixty keys tried in the window of Linux (the keypad, Menu, the keys of a remote control…), these two alone
// were wrong. A key of a letter is not repaired from its place: what it writes depends on the keyboard's language.

/** The keys without a name, by their place on the keyboard, and the names they have everywhere else. */
const NAMES: Record<string, string> = {
  Tab: "Tab",
  // The 5 of the keypad, when Num Lock is off.
  Numpad5: "Clear",
};

/** The name of a key as every other web view gives it. */
export function nameOfKey(key: string, code: string): string {
  return key === "Unidentified" ? (NAMES[code] ?? key) : key;
}

/**
 * Gives the keys their right names, for everything that hears them in the window. To call before anything else
 * listens to the keyboard: who listens to the window first hears first.
 */
export function nameKeys(target: EventTarget = window): void {
  const rename = (event: Event): void => {
    const { key, code } = event as KeyboardEvent;
    const name = nameOfKey(key, code);
    // An event is read only; a property of its own hides the one it was made with.
    if (name !== key) Object.defineProperty(event, "key", { value: name });
  };
  target.addEventListener("keydown", rename, true);
  target.addEventListener("keyup", rename, true);
}
