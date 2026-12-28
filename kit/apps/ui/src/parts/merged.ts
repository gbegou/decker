/** What the merge of somebody's changes has to tell, beside the tracked changes it left in the text. */

import type { Received } from "../wire/Received";
import { say } from "../words/words";

/** What a merge says of itself, whether the changes came from a shared place or from a Word file. */
type Merged = Pick<Received, "conflicts" | "same_sentence" | "moved"> & Partial<Pick<Received, "conflict_files" | "differences" | "told_apart">>;

/** The sentences to show, the ones that ask for something first. Empty when all is in the tracked changes. */
export function told(merged: Merged): string[] {
  const { conflicts, conflict_files: files = [], same_sentence: read, moved, differences = 0, told_apart: apart = [] } = merged;
  const choose = conflicts > 0 ? [say("sharing.conflicts", { count: conflicts })] : [];
  if (files.length > 0) choose.push(say("sharing.conflictFiles", { files: files.join(", ") }));
  const names = apart.map(([from, to]) => say("sharing.toldApart", { from, to })).join(" ");
  return [
    ...(choose.length > 0 ? [choose.join(" ")] : []),
    ...(differences > 0 ? [say("sharing.differences", { count: differences })] : []),
    ...(names !== "" ? [names] : []),
    ...(read > 0 ? [say("sharing.sameSentence", { count: read })] : []),
    ...(moved.length > 0 ? [say("sharing.moved", { moved: moved.join(". ") })] : []),
  ];
}
