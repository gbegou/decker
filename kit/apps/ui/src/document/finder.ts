// Find and replace in a document.

import type { Finder } from "../find/finder";
import type { Span } from "../wire/Span";
import type { OpenDocument } from "./open.svelte";
import { selectionOf } from "./review";
import { titleBlockHas } from "./titleBlock";

/** What the find bar searches in a document. `showTitleBlock` opens the panel of its title. */
export function documentFinder(document: OpenDocument, showTitleBlock: () => void): Finder<Span> {
  return {
    get revision() {
      return document.revision;
    },
    find: (query) => document.find(query),
    mark: (query) => document.found.mark(query),
    show: (span) => {
      if (span) document.input({ type: "Select", value: selectionOf({ type: "Span", value: span })! });
    },
    replace: (span, words) => document.run({ type: "ReplaceFound", value: { span, with: words } }),
    replaceAll: (query, words) => document.run({ type: "ReplaceAll", value: { query, with: words } }),
    titleBlock: {
      has: async (query) => {
        const whole = await document.whole();
        return whole !== null && titleBlockHas(whole.meta, query);
      },
      replace: (query, words) => document.run({ type: "ReplaceInTitleBlock", value: { query, with: words } }),
      show: showTitleBlock,
    },
  };
}
