// What find and replace says of the title block. The finds are in the pages' text; the title,
// the abstract and the keywords are written in a panel, so the bar only tells they match too.

import type { Metadata } from "../wire/Metadata";
import type { Query } from "../wire/Query";
import type { Text } from "../wire/Text";

/** The words of a text, whatever their styles; a formula or a citation is a gap. */
function wordsOf(text: Text): string {
  return text.map((inline) => (inline.kind.type === "Run" ? inline.kind.value.text : "\uFFFC")).join("");
}

/** Whether the title, the abstract or a keyword has the words looked for. */
export function titleBlockHas(meta: Metadata, query: Query): boolean {
  if (query.words === "") return false;
  const same = (words: string): string => (query.match_case ? words : words.toLowerCase());
  const wanted = same(query.words);
  return [wordsOf(meta.title), wordsOf(meta.summary), ...meta.keywords].some((words) => {
    const text = same(words);
    for (let at = text.indexOf(wanted); at >= 0; at = text.indexOf(wanted, at + 1)) {
      const around = [text[at - 1] ?? " ", text[at + wanted.length] ?? " "];
      if (!query.whole_words || !around.some((one) => /[\p{L}\p{N}]/u.test(one))) return true;
    }
    return false;
  });
}
