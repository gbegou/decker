// Find and replace in a presentation: in the texts of its slides and in the speaker notes.

import type { Finder } from "../find/finder";
import type { SlideSpan } from "../wire/SlideSpan";
import type { OpenPresentation } from "./open.svelte";

/**
 * What the find bar searches in a presentation. `showInNotes` is told the find to mark in the
 * notes field, which has no selection of the session; `null` when the find is elsewhere.
 */
export function slidesFinder(presentation: OpenPresentation, showInNotes: (span: SlideSpan | null) => void): Finder<SlideSpan> {
  return {
    get revision() {
      return presentation.revision;
    },
    find: (query) => presentation.find(query),
    mark: (query) => presentation.found.mark(query),
    show: (span) => {
      showInNotes(span?.site.type === "Notes" ? span : null);
      if (!span) return;
      if (span.site.type === "Notes") return presentation.show(span.slide);
      const { element, part } = span.site.value;
      const at = (offset: number) => ({ element, part, offset });
      presentation.select({ type: "Text", value: { from: at(span.start), to: at(span.end) } });
    },
    replace: (span, words) => presentation.run({ type: "ReplaceFound", value: { span, with: words } }),
    replaceAll: (query, words) => presentation.run({ type: "ReplaceAll", value: { query, with: words } }),
  };
}
