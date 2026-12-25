<!--
  The line over the pages of a chapter that is open alone: which one it is, and the way to the
  whole document, where what is common to the chapters is changed.
-->
<script lang="ts">
  import { say } from "../words/words";

  interface Props {
    /** The file of the chapter. */
    file: string;
    /** Shows the whole document. */
    onmain: () => void;
  }
  let { file, onmain }: Props = $props();
</script>

<div class="chapter" role="note" data-chapter-alone>
  <span>{say("chapter.alone", { file })}</span>
  <button type="button" onclick={onmain}>{say("openMain")}</button>
</div>

<style>
  .chapter {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    padding: 2px 12px;
    background: var(--panel);
    border-bottom: 1px solid var(--line);
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
</style>
