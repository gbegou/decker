<!--
  The list View, Edition opens: the pages dim what the edition chosen leaves out.
-->
<script lang="ts">
  import { EVERYTHING, editionName } from "../document/editions.svelte";
  import type { OpenDocument } from "../document/open.svelte";
  import type { Edition } from "../wire/Edition";
  import { say } from "../words/words";
  import ContextMenu, { type Line } from "./ContextMenu.svelte";

  interface Props {
    document: OpenDocument;
    /** Where the list opens, in pixels from the top left of the window. */
    x: number;
    y: number;
    /** Called when the list closes. */
    onclose: () => void;
  }
  let { document, x, y, onclose }: Props = $props();

  let editions = $state.raw<Edition[] | null>(null);
  // Asked once, when the list opens.
  $effect(() => {
    void document.editions().then((found) => {
      editions = found;
      if (found.length > 0) return;
      document.told = say("edition.none");
      onclose();
    });
  });

  const lines = $derived(
    (editions ?? []).map(
      (edition): Line => ({
        label: editionName(edition),
        note: edition.shows.join(", "),
        name: edition.id || "untagged",
        rule: edition.id === EVERYTHING,
        ticked: edition.id === (document.edition.chosen ?? EVERYTHING),
        run: () => document.edition.choose(edition.id),
      }),
    ),
  );
</script>

{#if lines.length > 0}
  <ContextMenu {lines} {x} {y} label={say("edition.edition")} {onclose} />
{/if}
