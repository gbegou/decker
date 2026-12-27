<!--
  The panel of the list item the caret is in: a numbered list can start at any
  number ("Number from"); the items after it count on from there.
-->
<script lang="ts">
  import { keptFields } from "../../document/kept.svelte";
  import type { Block } from "../../wire/Block";
  import type { ListItem } from "../../wire/ListItem";
  import { say } from "../../words/words";

  interface Props {
    item: ListItem;
    /** Changes the block: `change` gets a copy to modify. */
    onchange: (change: (copy: Block) => void) => void;
  }
  let { item, onchange }: Props = $props();
  const kept = keptFields();
</script>

<h2>{say("inspector.item")}</h2>
{#if item.ordered}
  <label>
    <span>{say("item.start")}</span>
    <input
      type="number"
      min="0"
      placeholder={say("item.startHint")}
      {@attach kept(() => item.start, (typed) => {
        // An empty field counts on from the item before.
        const number = Number.parseFloat(typed);
        const start = Number.isFinite(number) ? Math.max(Math.round(number), 0) : null;
        onchange((copy) => {
          if (copy.kind.type === "ListItem") copy.kind.value.start = start;
        });
      })}
    />
  </label>
{:else}
  <p class="empty">{say("item.bullets")}</p>
{/if}

<style>
  .empty {
    margin: 0;
    color: var(--ink-soft);
  }
</style>
