// The settings of the panel Document and layout, as the command search lists them.
//
// The list is made from what the panel itself draws: its groups and their fields (`fields.ts`, `captionFields.ts`), and
// `OWN_FIELDS`, whose names the panel takes from here. So a setting has one name, in any language, and a new one is
// found without a line written for it. A browser test reads every label of the panel and looks for it
// (`write/e2e/settings_search.test.mjs`).

import type { Place } from "../commands/search";
import type { Words } from "../words/en";
import { say } from "../words/words";
import { CAPTION_GROUPS, captionGroups, kindField } from "./captionFields";
import { LAYOUT } from "./fields";

/** What the panel shows beside the groups of the layout, by the name `DocumentPanel.write` knows each by. */
export const OWN_FIELDS = {
  Title: "whole.documentTitle",
  Authors: "whole.authors",
  Summary: "whole.summary",
  Keywords: "whole.keywords",
  date: "whole.date",
  language: "whole.language",
  editions: "edition.title",
  tags: "tags.title",
  base: "layout.base",
  paper: "layout.paper",
} as const satisfies Record<string, keyof Words>;

/** The list of kinds, above the options of captions: "Options for". */
export const KINDS = "captions-kind";
/** The kind whose panel opens for an option that only a kind has, such as its plural. */
const SOME_KIND = "figure";

/** A setting: its name, where it is, and the group it is in. */
interface Setting {
  path: string;
  words: keyof Words;
  /** The group it is in; the panel itself for the others. */
  of: keyof Words;
}

/** Every setting, in the order of the panel. */
function all(): Setting[] {
  const own = Object.entries(OWN_FIELDS).map(([path, words]) => ({ path, words, of: "toggleDocument" as const }));
  const groups = LAYOUT.flatMap((group) => {
    const fields = group.fields.map(({ path, words }) => ({ path, words, of: group.title }));
    const title = { path: fields[0]?.path ?? "", words: group.title, of: "toggleDocument" as const };
    if (!CAPTION_GROUPS.includes(group.title)) return [title, ...fields];
    // What a kind has and the whole document has not: its name, its plural.
    const ofKind = captionGroups(SOME_KIND).find((one) => one.title === group.title)?.fields ?? [];
    const more = ofKind.filter((field) => !fields.some((one) => one.words === field.words));
    const kinds = { path: KINDS, words: "layout.kind" as const, of: group.title };
    return [title, kinds, ...fields, ...more.map(({ path, words }) => ({ path, words, of: group.title }))];
  });
  return [...own, ...groups];
}

/** The settings for the command search; `go` opens the panel at the one of this path. */
export function settingPlaces(go: (path: string) => void): Place[] {
  return all().map(({ path, words, of }) => ({ key: `${of} ${words}`, name: say(words), note: say(of), isSetting: true, go: () => go(path) }));
}

/** Where a field is: the title of the group to unfold, and the kind to choose; `null` for none. */
export function whereIs(path: string): { group: keyof Words | null; kind: string | null } {
  const ofKind = kindField(path);
  if (ofKind) return { group: ofKind.group.title, kind: ofKind.kind };
  if (path === KINDS) return { group: "layout.captions", kind: null };
  return { group: LAYOUT.find((group) => group.fields.some((field) => field.path === path))?.title ?? null, kind: null };
}
