<!-- An entry of a bibliography in the list: who and when, the title, where it was published. -->
<script lang="ts">
  import Icon from "$ui/icons/Icon.svelte";
  import { authorsLine, kindLabel } from "$ui/parts/bibliography/bibEntries";
  import type { BibEntryRow } from "$ui/wire/BibEntryRow";
  import { say } from "$ui/words/words";

  let { entry }: { entry: BibEntryRow } = $props();
</script>

<span class="line">
  <span class="who">{authorsLine(entry, say("bibliography.and"), say("bibliography.etAl")) || entry.key}</span>
  <span class="year">{entry.year}</span>
  {#if entry.missing.length > 0}<span class="badge warn">{say("manager.entryIncomplete")}</span>{/if}
  {#if entry.summary}<span class="mark" data-tip={say("manager.summary")}><Icon name="note" size={13} /></span>{/if}
  {#if entry.attached.length > 0}<span class="mark" data-tip={say("manager.files")}><Icon name="file" size={13} /></span>{/if}
</span>
<span class="title" data-tip={entry.title}>{entry.title || kindLabel(entry.kind)}</span>
{#if entry.container}<span class="where">{entry.container}</span>{/if}

<style>
  .line {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }
  .who,
  .title,
  .where {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .who {
    font-weight: 600;
  }
  .year {
    flex: 1;
    color: var(--ink-soft);
  }
  .mark {
    display: flex;
    color: var(--ink-soft);
  }
  .where {
    color: var(--ink-soft);
    font-size: var(--text-tiny);
  }
</style>
