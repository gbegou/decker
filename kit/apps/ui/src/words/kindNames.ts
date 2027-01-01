// The kinds of things with captions, numbered titles and references, in the language of the interface.

import { known, say } from "./words";

/** The name of a kind; one that the author made up has that of the document, `own`, or else its key. */
export function nameOfKind(key: string, own?: string): string {
  const name = [`kind.${key}`, `shape.${key}`].find(known);
  return name ? say(name as never) : (own ?? key);
}
