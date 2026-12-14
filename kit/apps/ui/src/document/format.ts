// What the character formats of decker Write need besides the session: the address a
// link takes from what was typed, the colour of a highlight, the switches of the
// script (raised, lowered).

import type { CharStyle } from "../wire/CharStyle";
import type { Color } from "../wire/Color";
import type { Script } from "../wire/Script";
import type { StyleChange } from "../wire/StyleChange";

/** Which value the bar of a format asks for: an address, a colour, a style's name. */
export type FormatMode = "link" | "color" | "named";

/** The colour of a highlight, as a marker pen's. */
export const HIGHLIGHT: Color = { red: 255, green: 255, blue: 0 };

/** The colour a text colour starts with: a dark red, which reads well on white. */
export const RED: Color = { red: 192, green: 0, blue: 0 };

/**
 * The address a link takes from what the person typed: `example.org` and
 * `www.example.org` are web addresses (`https://…`), `ana@example.org` a mail
 * address, `doi:10.1/x` stays as it is. `null` for an empty field, which removes the
 * link. Anything else is kept as typed: it may be the label of a place in the document.
 */
export function addressOf(typed: string): string | null {
  const address = typed.trim();
  if (address === "") return null;
  if (/^[a-z][a-z0-9+.-]*:/i.test(address)) return address;
  if (address.includes("@") && !address.includes(" ")) return `mailto:${address}`;
  if (/^[^\s/]+\.[a-z]{2,}(\/\S*)?$/i.test(address)) return `https://${address}`;
  return address;
}

/** The address of a page or a mail to open for a link; `null` when it is neither. */
export function openable(address: string): string | null {
  const doi = /^doi:(.+)$/i.exec(address);
  if (doi) return `https://doi.org/${doi[1]}`;
  return /^(https?:\/\/|mailto:)\S+$/i.test(address) ? address : null;
}

/**
 * What a button of the script does: raised text becomes plain when raised again,
 * and lowered text raised when raised.
 */
export function scriptChange(style: CharStyle | undefined, wanted: Script): StyleChange {
  return { type: "Script", value: style?.script === wanted ? "Normal" : wanted };
}

/** What the highlight button does: a highlight is taken away, plain text highlighted. */
export function highlightChange(style: CharStyle | undefined): StyleChange {
  return { type: "Highlight", value: style?.highlight ? null : HIGHLIGHT };
}
