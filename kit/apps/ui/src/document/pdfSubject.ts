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
    keep: (kept, before) => {
      // The title block and the layout are the main document's: the choices are for this file only.
      if (document.chapter) return;
      if (kept.meta && !same(kept.meta, before.meta)) document.run({ type: "SetMetadata", value: kept.meta });
      if (layout && kept.standard !== before.standard) {
        document.run({ type: "SetLayout", value: { ...layout, output: { ...layout.output, pdf_standard: kept.standard } } });
      }
    },
    reach: (problem) => document.reach(problem),
  };
}

/** A presentation, whose settings say the standard and the slides. */
export function slidesPdf(presentation: OpenPresentation): PdfSubject {
  return {
    hasSlides: true,
    kept: () => {
      const { model } = presentation;
      const { pdf_standard = "", pdf_slides = "Handout" } = model?.settings ?? {};
      return Promise.resolve({ standard: pdf_standard, meta: model?.meta ?? null, slides: pdf_slides });
    },
    check: (choices) => presentation.checkPdf(choices),
    keep: (kept, before) => {
      const settings = presentation.model?.settings;
      if (kept.meta && !same(kept.meta, before.meta)) presentation.run({ type: "SetMetadata", value: kept.meta });
      const pdf_slides = kept.slides ?? before.slides ?? "Handout";
      if (settings && (kept.standard !== before.standard || !same(pdf_slides, before.slides))) {
        presentation.run({ type: "SetSettings", value: { ...settings, pdf_standard: kept.standard, pdf_slides } });
      }
    },
    reach: (problem) => presentation.reach(problem),
  };
}
