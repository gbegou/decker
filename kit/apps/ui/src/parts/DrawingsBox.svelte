<!--
  The question asked once for a document, before an export to LaTeX has the LaTeX of the computer typeset the
  drawings the document has in LaTeX code (TikZ). They are programs, and the document may come from anybody.
  Without them, the rest is exported. Escape, and a click beside the box, export nothing.
-->
<script lang="ts">
  import type { FileWork } from "../session/fileWork.svelte";
  import { say } from "../words/words";
  import { dialog } from "./dialog";

  interface Props {
    work: FileWork;
  }
  let { work }: Props = $props();

  let leave: HTMLButtonElement | undefined = $state();
  // Enter gives the answer that runs nothing.
  $effect(() => leave?.focus());
</script>

{#if work.drawings}
  {@const { files, answer } = work.drawings}
  <div class="veil" role="presentation" onclick={(event) => event.target === event.currentTarget && answer(null)}>
    <div class="dialog box" role="alertdialog" tabindex="-1" aria-labelledby="drawings-question" aria-describedby="drawings-hint" use:dialog={() => answer(null)}>
      <h2 id="drawings-question">{say("drawings.question")}</h2>
      <p id="drawings-hint">{say("drawings.hint")}</p>
      <p class="files">{files.join(", ")}</p>
      <div class="end">
        <button type="button" data-answer="cancel" onclick={() => answer(null)}>{say("settings.cancel")}</button>
        <button type="button" data-answer="leave" bind:this={leave} onclick={() => answer("Leave")}>{say("drawings.leave")}</button>
        <button type="button" class="main" data-answer="agree" onclick={() => answer("Agreed")}>{say("drawings.agree")}</button>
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
  .files {
    overflow-wrap: anywhere;
    max-height: 6em;
    overflow-y: auto;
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
