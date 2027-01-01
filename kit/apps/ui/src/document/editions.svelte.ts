// The editions of a document: what their choice is called, and the view of one, where the pages dim what it
// leaves out (View, Edition). The session says where that is, for the pages on screen, as for the labels
// (labelMarks.svelte.ts). Nothing of it is printed.

import type { Backend } from "../backend/backend";
import type { Edition } from "../wire/Edition";
import type { SessionId } from "../wire/SessionId";
import type { Spot } from "../wire/Spot";
import type { Words } from "../words/en";
import { say } from "../words/words";
import { fileNameOf } from "../backend/files";

/** The id of the edition that leaves nothing out, which every document has. */
export const EVERYTHING = "all";
/** The ids of the two editions every presentation has. */
export const TALK = "talk";
export const HANDOUT = "handout";
/** The tag of the slides that no edition shows. */
export const DRAFT = "draft";

/** What the editions nobody made are called, by their ids. The one without an id is what a document prints by itself. */
const BUILT_IN: Partial<Record<string, keyof Words>> = {
  "": "edition.untagged",
  [EVERYTHING]: "edition.everything",
  [TALK]: "edition.talk",
  [HANDOUT]: "edition.handout",
  questions: "edition.questions",
  booklet: "edition.booklet",
};

/** What an edition is called; `slides` for one of a presentation. */
export function editionName(edition: Edition, slides = false): string {
  if (slides && edition.id === EVERYTHING) return say("edition.everySlide");
  const words = BUILT_IN[edition.id];
  return edition.name || (words ? say(words) : edition.id);
}

/** What an edition does with the tags, in a sentence. */
function tagsHint(edition: Edition): string {
  if (edition.id === EVERYTHING) return say("edition.everythingHint");
  if (edition.shows.length === 0) return say("edition.untaggedHint");
  return say("edition.showsOnly", { tags: edition.shows.join(", ") });
}

/** What an edition of a presentation shows, in a sentence. */
function slidesHint(edition: Edition): string {
  switch (edition.id) {
    case TALK:
      return say("edition.talkHint");
    case HANDOUT:
      return say("edition.handoutHint");
    case EVERYTHING:
      return say("edition.everySlideHint");
    default:
      return say("edition.showsSlides", { tags: edition.shows.join(", ") });
  }
}

/** What an edition prints, in a sentence or two; `slides` for one of a presentation. */
export function editionHint(edition: Edition, slides = false): string {
  if (slides) return slidesHint(edition);
  const answers = { space: "", booklet: say("edition.answers.bookletHint"), none: say("edition.answers.noneHint") }[edition.exam.answers];
  return [tagsHint(edition), answers].filter(Boolean).join(" ");
}

/** An edition with a name, which shows no tags. */
export const newEdition = (id: string): Edition => ({ id, name: "", shows: [], values: "", exam: { answers: "space", question_text: false } });

/** Words of a field as tags, each once. A tag has no space; a comma between two is taken for one. */
export const tagsOf = (typed: string): string[] => [...new Set(typed.split(/[\s,;]+/).filter((tag) => tag !== ""))];

/**
 * The tags something is only in, with one more, or without it when it is there. No tags is everywhere. A draft is
 * nowhere: it takes the other tags away, and any other takes that one away.
 */
export function toggled(only: readonly string[], tag: string): string[] {
  if (only.includes(tag)) return only.filter((one) => one !== tag);
  return tag === DRAFT ? [DRAFT] : [...only.filter((one) => one !== DRAFT), tag];
}

/** Whether there is an edition to choose: more than one can be made. A presentation always has two, the talk and the handout. */
export const isChoice = (editions: readonly Edition[]): boolean => editions.length > 1;

/** The ids every document can have without anyone making the edition (`built_in.rs`), beside that of everything. */
const OFFERED: readonly string[] = ["", "questions", "booklet"];

/**
 * The editions ticked by themselves when a PDF is made of each: all of them, but the one that leaves nothing out only
 * when nobody made any. It is the rule of `to_hand_out` in `decker-doc`, which the command line follows.
 */
export function toHandOut(editions: readonly Edition[]): Edition[] {
  const hasOwn = editions.some((edition) => edition.id !== EVERYTHING && !OFFERED.includes(edition.id));
  return editions.filter((edition) => !hasOwn || edition.id !== EVERYTHING);
}

/** An edition to write a file of, and what tells that file from the others. */
export interface EditionCopy {
  id: string;
  name: string;
}

/**
 * What tells the files of several editions apart, in the order given: "Answer key" for "exam - Answer key.pdf". Empty
 * for the copy a document gives by itself, which keeps the name the person typed; in an exam it is the paper. Two
 * editions with one name have their ids too, so that no file is written over another. `words` are the names of the
 * editions nobody named, in the language of the document and not in that of the interface: others get the files.
 */
export function copyNames(editions: readonly Edition[], words: Partial<Record<string, string>>): string[] {
  const isExam = editions.some((edition) => edition.id === "questions" || edition.id === "booklet");
  const plain = isExam ? (words.paper ?? "") : "";
  const names = editions.map((edition) => (edition.id === "" && !edition.name ? plain : fileNameOf(edition.name || (words[edition.id] ?? edition.id))));
  // Some systems take "Key" and "key" for one file.
  const alike = (name: string): number => names.filter((one) => one.toLowerCase() === name.toLowerCase()).length;
  return names.map((name, rank) => (alike(name) > 1 ? `${name} (${editions[rank]?.id ?? rank})` : name));
}

/** The tags of a document, from the editions it can be made in: the one that has everything shows them all. */
export const tagsAmong = (editions: readonly Edition[]): string[] => [...new Set(editions.flatMap((edition) => edition.shows))];

/** An id for an edition with this name, which none of `taken` is: it is in the file, and on the command line. */
export function editionId(name: string, taken: readonly string[]): string {
  const plain = name.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
  const base = plain.replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "") || "edition";
  const isFree = (id: string): boolean => id !== EVERYTHING && !taken.includes(id);
  if (isFree(base)) return base;
  for (let rank = 2; ; rank += 1) if (isFree(`${base}-${rank}`)) return `${base}-${rank}`;
}

/** The edition the pages are seen in. */
export class EditionView {
  /** Its id; `null` while nothing is dimmed. */
  chosen = $state<string | null>(null);
  /** Where what it leaves out is, on the pages shown, as the session last said. */
  spots = $state.raw<Spot[]>([]);
  /** The number of the last question: an older answer is dropped. */
  private asked = 0;

  constructor(private readonly backend: Backend, private readonly session: SessionId) {}

  /** Dims what an edition leaves out; `null` for nothing. */
  choose(id: string | null): void {
    this.chosen = id === EVERYTHING ? null : id;
    this.asked += 1;
    this.spots = [];
  }

  /** Asks where that is on the pages `first` to `last`, and keeps the answer. */
  async refresh(first: number, last: number): Promise<void> {
    if (this.chosen === null) return;
    const asking = ++this.asked;
    const reply = await this.backend.call({ type: "LeftOut", value: { session: this.session, edition: this.chosen, first, last } });
    if (asking === this.asked && reply.type === "LeftOut") this.spots = reply.value;
  }
}
