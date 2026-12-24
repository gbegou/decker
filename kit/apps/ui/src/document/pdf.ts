/** The choices of an export as PDF. */
import type { PdfChoices } from "../wire/PdfChoices";

/** Everything as the document says, on all its pages. */
export const AS_THE_DOCUMENT_SAYS: PdfChoices = { standard: null, tagged: true, pages: "", metadata: null, hide_authors: null };
