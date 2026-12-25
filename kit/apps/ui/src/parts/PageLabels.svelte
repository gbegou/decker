<!--
  The labels of a page, in its margin beside what they name (View, Show labels). The entries of
  the index are among them, in italics: they print nothing where they are. A click on one opens
  its field in Properties.
-->
<script lang="ts">
  import { labelLines, LINE } from "../document/labelLines";
  import type { LabelMark } from "../wire/LabelMark";
  import { say } from "../words/words";

  interface Props {
    /** The labels of the pages on screen. */
    marks: LabelMark[];
    /** The page, from 0. */
    page: number;
    /** The pixels of a point. */
    scale: number;
    /** Called with the label clicked. */
    onopen: (mark: LabelMark) => void;
  }
  let { marks, page, scale, onopen }: Props = $props();
</script>

{#each labelLines(marks, page, scale) as { mark, top } (JSON.stringify([mark.selection, mark.panel]))}
  <!-- The page under it does not take the click. Out of the Tab order: the panels are reached by F6. -->
  <button
    type="button"
    tabindex="-1"
    data-label-mark={mark.name}
    class:right={mark.right}
    class:index={mark.index}
    style:top="{top}px"
    style:height="{LINE}px"
    style:max-width="{Math.max(mark.margin * scale - 8, 24)}px"
    data-tip={say(mark.index ? "labels.entry" : "labels.label", { name: mark.name })}
    onmousedown={(event) => (event.stopPropagation(), event.preventDefault())}
    onclick={() => onopen(mark)}
  >
    {mark.name}
  </button>
{/each}

<style>
  button {
    position: absolute;
    left: 4px;
    min-height: 0;
    padding: 0 3px;
    border: 0;
    border-radius: 2px;
    overflow: hidden;
    background: var(--paper-accent-soft);
    /* On the paper, which is white in the dark theme too. */
    color: var(--paper-accent);
    font: 10px/14px var(--mono);
    text-overflow: ellipsis;
    white-space: nowrap;
    cursor: pointer;
  }
  button.right {
    left: auto;
    right: 4px;
  }
  button.index {
    font-style: italic;
  }
</style>
