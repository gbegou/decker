<!--
  The question asked before several files are written, when some are in the folder already: the system's box asked about
  the name the person typed only. Escape, and a click beside the box, export nothing.
-->
<script lang="ts">
  import { fileAt } from "../backend/files";
  import type { FileWork } from "../session/fileWork.svelte";
  import { say } from "../words/words";
  import { dialog } from "./dialog";

  interface Props {
    work: FileWork;
  }
  let { work }: Props = $props();

  let cancel: HTMLButtonElement | undefined = $state();
  // Enter on a question nobody read must not lose a file.
  $effect(() => cancel?.focus());
</script>

{#if work.replaced}
  {@const { files, answer } = work.replaced}
  <div class="veil" role="presentation" onclick={(event) => event.target === event.currentTarget && answer(false)}>
    <div class="dialog box" role="alertdialog" tabindex="-1" aria-labelledby="replace-question" aria-describedby="replace-hint" use:dialog={() => answer(false)}>
      <h2 id="replace-question">{say("export.replace", { count: files.length })}</h2>
      <p id="replace-hint">{say("export.replaceHint")}</p>
      <ul>
        {#each files as file}<li>{fileAt(file)}</li>{/each}
      </ul>
      <div class="end">
        <button type="button" data-answer="cancel" bind:this={cancel} onclick={() => answer(false)}>{say("settings.cancel")}</button>
        <button type="button" class="main" data-answer="replace" onclick={() => answer(true)}>{say("export.replaceAll")}</button>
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
  ul {
    margin: 0;
    padding-left: var(--space-6);
    max-height: 40vh;
    overflow: auto;
    overflow-wrap: anywhere;
  }
  .end {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
