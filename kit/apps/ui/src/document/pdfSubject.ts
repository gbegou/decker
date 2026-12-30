/**
 * What the box "Export as PDF" exports: an open document or an open presentation, seen through
 * the few things it needs of either (`PdfSubject`).
 */
import type { Layout } from "../wire/Layout";
import type { OpenPresentation } from "../slides/open.svelte";
import type { OpenDocument } from "./open.svelte";
import { same, type PdfSubject } from "./pdf";

/** A document, whose layout says the standard; or a Typst project, which says nothing. */
export function documentPdf(document: OpenDocument): PdfSubject {
  let layout: Layout | null = null;
  return {
    hasSlides: false,
    chapter: document.chapter?.file ?? null,
    kept: async () => {
      const whole = document.sourceOnly ? null : await document.whole();
      layout = whole?.layout ?? null;
      const changes = document.sourceOnly ? 0 : ((await document.review())?.changes.length ?? 0);
      return { standard: layout?.output.pdf_standard ?? "", meta: whole?.meta ?? null, slides: null, changes };
    },
    check: (choices) => (document.sourceOnly ? Promise.resolve(null) : document.checkPdf(choices)),
    keep: async (kept, before) => {
      // The title block and the layout are the main document's: the choices are for this file only.
      if (document.chapter) return;
      await document.quietly(() => {
        const meta = kept.meta && !same(kept.meta, before.meta) ? kept.meta : null;
        const changed = layout && kept.standard !== before.standard ? layout : null;
        if (meta) document.run({ type: "SetMetadata", value: meta });
        if (changed) {
          document.run({ type: "SetLayout", value: { ...changed, output: { ...changed.output, pdf_standard: kept.standard } } });
        }
        return meta !== null || changed !== null;
      });
    },
    reach: (problem) => document.reach(problem),
  };
}

/** A presentation, whose settings say the standard and what a page is. */
export function slidesPdf(presentation: OpenPresentation): PdfSubject {
  return {
    hasSlides: true,
    kept: () => {
      const { model } = presentation;
      const { pdf_standard = "", pdf_slides = "Slides" } = model?.settings ?? {};
      return Promise.resolve({ standard: pdf_standard, meta: model?.meta ?? null, slides: pdf_slides });
    },
    check: (choices) => presentation.checkPdf(choices),
    keep: (kept, before) =>
      presentation.quietly(() => {
        const meta = kept.meta && !same(kept.meta, before.meta) ? kept.meta : null;
        const pdf_slides = kept.slides ?? before.slides ?? "Slides";
        const changed = kept.standard !== before.standard || !same(pdf_slides, before.slides);
        const settings = changed ? (presentation.model?.settings ?? null) : null;
        if (meta) presentation.run({ type: "SetMetadata", value: meta });
        if (settings) {
          presentation.run({ type: "SetSettings", value: { ...settings, pdf_standard: kept.standard, pdf_slides } });
        }
        return meta !== null || settings !== null;
      }),
    reach: (problem) => presentation.reach(problem),
  };
}
