// What each filter of a bibliography is called, at the side and on the button that opens them in a narrow window.

import type { Filter } from "$ui/library/browse";
import { kindLabel } from "$ui/parts/bibliography/bibEntries";
import { say } from "$ui/words/words";

/** The words of the filters without a value of their own. */
export const FILTER_WORDS = { all: "manager.all", incomplete: "manager.incomplete", unread: "manager.toRead", duplicates: "manager.duplicates" } as const;

/** What a filter is called: its words, a keyword, a type, or the document whose entries it keeps. */
export function filterName(filter: Filter): string {
  switch (filter.type) {
    case "keyword":
      return filter.value;
    case "kind":
      return kindLabel(filter.value);
    case "cited":
      return filter.name;
    default:
      return say(FILTER_WORDS[filter.type]);
  }
}
