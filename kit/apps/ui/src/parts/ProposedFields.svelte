<!--
  The fields a proposal would change, each with its value now and the one proposed: of a theme, a layout,
  the title block of a presentation, the layout of a document. The same list in both review panels.
-->
<script lang="ts">
  import type { Shown, ShownChange } from "../document/proposedFields";
  import { say } from "../words/words";

  interface Props {
    changes: ShownChange[];
  }
  let { changes }: Props = $props();
</script>

{#snippet value(shown: Shown)}
  {#if "words" in shown}
    <span>{shown.words}</span>
  {:else}
    {#each shown.colors as color}
      <span class="color" style:background={color} role="img" aria-label={color} data-tip={color}></span>
    {/each}
  {/if}
{/snippet}

<ul aria-label={say("review.fieldChanges")} data-proposed-fields>
  {#each changes as change}
    <li>
      {change.name}: {@render value(change.before)} <span role="img" aria-label={say("review.becomes")}>→</span>
      {@render value(change.to)}
    </li>
  {/each}
</ul>

<style>
  ul {
    margin: 0;
    padding-left: 18px;
    overflow-wrap: anywhere;
  }
  .color {
    display: inline-block;
    width: 14px;
    height: 14px;
    border: 1px solid var(--line);
    vertical-align: -2px;
  }
</style>
