<!-- The entries an assistant proposes that the library does not have, above the filters. -->
<script lang="ts">
  import type { LibraryProposal } from "$ui/wire/LibraryProposal";
  import { say } from "$ui/words/words";

  interface Props {
    proposals: LibraryProposal[];
    onreview: (proposal: LibraryProposal) => void;
  }
  let { proposals, onreview }: Props = $props();

  /** The entries proposed that are new. */
  const added = $derived(proposals.filter((proposal) => proposal.what.type === "Entry" && proposal.what.value.key === null));

  /** The title of what is proposed, or who proposes it. */
  function titleOf({ what, by }: LibraryProposal): string {
    return what.type === "Entry" ? (what.value.fields.find((field) => field.name === "title")?.value ?? by) : "";
  }
</script>

{#if added.length > 0}
  <div class="proposed">
    <h3>{say("manager.proposals")}</h3>
    {#each added as proposal (proposal.id)}
      <button type="button" class="row-button" onclick={() => onreview(proposal)}>{titleOf(proposal)}</button>
    {/each}
  </div>
{/if}

<style>
  .proposed {
    margin: var(--space-4) var(--space-3) 0;
    padding: var(--space-3) var(--space-2);
    border-radius: var(--radius);
    background: var(--accent-soft);
  }
  .proposed h3 {
    padding: 0 var(--space-4);
  }
</style>
