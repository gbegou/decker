<!--
  The question asked in the window of a chapter before an export: this chapter alone, or the whole document?
  Escape, and a click beside the box, export nothing.
-->
<script lang="ts">
  import type { FileWork } from "../session/fileWork.svelte";
  import { say } from "../words/words";
  import { dialog } from "./dialog";

  interface Props {
    work: FileWork;
  }
  let { work }: Props = $props();

  let alone: HTMLButtonElement | undefined = $state();
  // Enter exports what the window shows.
  $effect(() => alone?.focus());
</script>

{#if work.part}
  {@const { answer } = work.part}
  <div class="veil" role="presentation" onclick={(event) => event.target === event.currentTarget && answer(null)}>
    <div class="dialog box" role="alertdialog" tabindex="-1" aria-labelledby="part-question" aria-describedby="part-hint" use:dialog={() => answer(null)}>
      <h2 id="part-question">{say("export.part")}</h2>
      <p id="part-hint">{say("export.partHint")}</p>
      <div class="end">
        <button type="button" data-answer="cancel" onclick={() => answer(null)}>{say("settings.cancel")}</button>
        <button type="button" data-answer="whole" onclick={() => answer("whole")}>{say("pdf.whole")}</button>
        <button type="button" class="main" data-answer="chapter" bind:this={alone} onclick={() => answer("chapter")}>{say("pdf.chapter")}</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .box {
    width: 440px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 20px;
  }
  p {
    color: var(--ink-soft);
  }
  .end {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 8px;
  }
  .end button {
    white-space: nowrap;
  }
</style>
