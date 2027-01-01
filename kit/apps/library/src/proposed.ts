// What an assistant proposes for a library, as its window lists it.

import type { LibraryProposal } from "$ui/wire/LibraryProposal";

/** The proposals that are entries the library does not have: those for an entry show beside it. */
export const newEntries = (proposals: readonly LibraryProposal[]): LibraryProposal[] =>
  proposals.filter((proposal) => proposal.what.type === "Entry" && proposal.what.value.key === null);
