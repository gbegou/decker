<!--
  The list View, Edition opens: the pages, or the strip of slides, dim what the edition chosen leaves out. In
  decker Talk it chooses the edition presented.
-->
<script lang="ts">
  import { EVERYTHING, editionName, HANDOUT, TALK } from "../document/editions.svelte";
  import type { Edition } from "../wire/Edition";
  import { say } from "../words/words";
  import ContextMenu, { type Line } from "./ContextMenu.svelte";

  interface Props {
    /** Finds the editions to choose from. */
    find: () => Promise<Edition[]>;
    /** The id of the one chosen now. */
    chosen: string;
    /** Whether they are those of a presentation. */
    slides?: boolean;
    /** Chooses one. */
    onchoose: (id: string) => void;
    /** Whether one has nothing to show: it cannot be chosen. */
    isEmpty?: (edition: Edition) => boolean;
    /** Called instead of showing an empty list. */
    onnone?: () => void;
    /** Where the list opens, in pixels from the top left of the window. */
    x: number;
    y: number;
    /** Called when the list closes. */
    onclose: () => void;
  }
  let { find, chosen, slides = false, onchoose, isEmpty = () => false, onnone = () => {}, x, y, onclose }: Props = $props();

  let editions = $state.raw<Edition[] | null>(null);
  // Asked once, when the list opens.
  $effect(() => {
    void find().then((found) => {
      editions = found;
      if (found.length > 0) return;
      onnone();
      onclose();
    });
  });

  /** What is said beside an edition: the tags it shows, but for the two whose name is their tag. */
  const noteOf = (edition: Edition): string => (slides && [TALK, HANDOUT].includes(edition.id) ? "" : edition.shows.join(", "));

  const lines = $derived(
    (editions ?? []).map(
      (edition): Line => ({
        label: editionName(edition, slides),
        note: isEmpty(edition) ? say("edition.empty") : noteOf(edition),
        enabled: !isEmpty(edition),
        name: edition.id || "untagged",
        rule: edition.id === EVERYTHING,
        ticked: edition.id === chosen,
        run: () => onchoose(edition.id),
      }),
    ),
  );
</script>

{#if lines.length > 0}
  <ContextMenu {lines} {x} {y} label={say("edition.edition")} {onclose} />
{/if}
