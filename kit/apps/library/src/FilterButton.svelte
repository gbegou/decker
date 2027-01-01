<!--
  The button over the search that opens the filters, in a window too narrow to show them at the side. It says which one is
  on, so that a short list is never a surprise, and how many proposals wait among them.
-->
<script lang="ts">
  import Icon from "$ui/icons/Icon.svelte";
  import type { Filter } from "$ui/library/browse";
  import type { LibraryProposal } from "$ui/wire/LibraryProposal";
  import { say } from "$ui/words/words";
  import { filterName } from "./filterName";
  import { newEntries } from "./proposed";

  interface Props {
    filter: Filter;
    proposals: LibraryProposal[];
    open: boolean;
    /** Opens or closes them. They hang under the button, whose lower edge is at `top`. */
    ontoggle: (top: number) => void;
  }
  let { filter, proposals, open, ontoggle }: Props = $props();

  let button: HTMLButtonElement | undefined = $state();
  const waiting = $derived(newEntries(proposals).length);

  /** Gives the button the keyboard back. */
  export function focus(): void {
    button?.focus();
  }
</script>

<div class="narrow">
  <button type="button" bind:this={button} data-filters-button aria-expanded={open} onclick={() => ontoggle((button?.offsetTop ?? 0) + (button?.offsetHeight ?? 0))}>
    <span class="name">{say("manager.filter", { name: filterName(filter) })}{waiting > 0 ? ` · ${say("manager.filterProposals", { count: waiting })}` : ""}</span>
    <Icon name="down" size={12} />
  </button>
</div>

<style>
  .narrow {
    display: none;
    padding: var(--space-4) var(--space-5) 0;
  }
  button {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    max-width: 100%;
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  /* The width under which BibliographyWindow has no column for them. */
  @media (max-width: 900px) {
    .narrow {
      display: block;
    }
  }
</style>
