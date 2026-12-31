<!--
  The status bar of a presentation: the usual bar, with the language at the caret (the
  words', else the text box's, else the presentation's), the spelling switch and the notice
  of a language that has no dictionary. The same parts as Write's (`WriteStatus.svelte`); here
  everything the language needs is in the model the window already has.
-->
<script lang="ts">
  import { languageName } from "../../document/languages";
  import { boxOf, languageAtCaret } from "../../slides/languageChoice";
  import { findElement } from "../../slides/model";
  import type { OpenPresentation } from "../../slides/open.svelte";
  import type { Macros } from "../../macros/macros.svelte";
  import StatusBar from "../StatusBar.svelte";

  interface Props {
    presentation: OpenPresentation;
    counts: { name: string; text: string }[];
    zoom: number;
    /** Called when the language is clicked: where to open the list, in pixels. */
    onchoose: (x: number, y: number) => void;
    /** Opens the problems; `null` while they show. */
    onproblems?: (() => void) | null;
    macros?: Macros;
  }
  let { presentation, counts, zoom, onchoose, onproblems = null, macros }: Props = $props();

  const name = $derived.by(() => {
    const id = boxOf(presentation.selection);
    const box = id === null ? null : findElement(presentation.model, id)?.attrs.language;
    const run = presentation.text?.style.language;
    return languageName(languageAtCaret(run, box, presentation.model?.meta.language ?? "en"));
  });
</script>

<StatusBar
  document={presentation}
  {onproblems}
  {macros}
  {counts}
  {zoom}
  language={{
    name,
    choose: (button) => {
      const box = button.getBoundingClientRect();
      onchoose(box.left, box.top);
    },
    spelling: presentation.spell.on,
    toggle: () => presentation.spell.setOn(!presentation.spell.on),
    missing: presentation.spell.noDictionary.map((tag) => ({ tag, name: languageName(tag) })),
    folder: presentation.spell.folder,
    dismiss: (tag) => presentation.spell.dismiss(tag),
  }}
/>
