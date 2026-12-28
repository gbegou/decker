// A comparison of a document with one of its versions, as a window holds it while it shows.

import type { Compared } from "../wire/Compared";
import type { OpenDocument } from "./open.svelte";

/** What changed since a version, with the pages that show it. */
export interface ShownComparison extends Omit<Compared, "session"> {
  /** The version, as one line: who saved it and when, and its description. */
  since: string;
  /** The pages, in a session of their own: to be closed with the view. */
  pages: OpenDocument;
}
