<!--
  The mark that the debug mode is on, with where its log is, or that a problem is being
  recorded, with the button that ends the recording. Shown in the status bar, or in a corner of
  the windows that have none.
-->
<script lang="ts">
  import type { Diagnosis } from "../../diagnosis/diagnosis.svelte";
  import { say } from "../../words/words";

  interface Props {
    diagnosis: Diagnosis;
  }
  let { diagnosis }: Props = $props();
</script>

{#if diagnosis.state.recording}
  <span class="recording" role="status" data-status="recording">
    <span class="dot"></span>
    {say("diagnosis.recording")}
    <button type="button" disabled={diagnosis.busy} onclick={() => void diagnosis.record()}>{say("diagnosis.stop")}</button>
  </span>
{:else if diagnosis.state.debug}
  <span class="debug" data-status="debug" data-tip={diagnosis.state.log_file}>
    <strong>{say("diagnosis.debugMark")}</strong>
    <span class="path">{diagnosis.state.log_file}</span>
  </span>
{/if}

<style>
  .recording,
  .debug {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    max-width: 100%;
    color: var(--warning);
    white-space: nowrap;
    font-size: var(--text-small);
  }
  .recording {
    color: var(--error);
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: currentColor;
  }
  .recording button {
    padding: 0 8px;
    font-size: var(--text-small);
  }
  /* The path gives way before anything else of the bar does; its whole is in the title. */
  .path {
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--ink-soft);
    user-select: text;
  }
</style>
