<!--
  The question asked before the window leaves a file with changes that are not saved
  (`session/leaving.svelte.ts`), or before something reads the file it keeps open. Escape, and a click beside the box, stay in the file.
-->
<script lang="ts">
  import type { Leaving } from "../session/leaving.svelte";
  import { say } from "../words/words";
  import { dialog } from "./dialog";

  interface Props {
    leaving: Leaving;
  }
  let { leaving }: Props = $props();

  let save: HTMLButtonElement | undefined = $state();
  // Enter saves: the answer that loses nothing.
  $effect(() => save?.focus());
</script>

{#if leaving.asked}
  {@const { name, stays, answer } = leaving.asked}
  <div class="veil" role="presentation" onclick={(event) => event.target === event.currentTarget && answer("stay")}>
    <div class="dialog box" role="alertdialog" tabindex="-1" aria-labelledby="leave-question" aria-describedby="leave-hint" use:dialog={() => answer("stay")}>
      <h2 id="leave-question">{say("leave.question", { name })}</h2>
      <p id="leave-hint">{say(stays ? "leave.first" : "leave.hint")}</p>
      <div class="end">
        <button type="button" data-answer="stay" onclick={() => answer("stay")}>{say("settings.cancel")}</button>
        {#if !stays}
          <button type="button" data-answer="drop" onclick={() => answer("drop")}>{say("leave.drop")}</button>
        {/if}
        <button type="button" class="main" data-answer="save" bind:this={save} onclick={() => answer("save")}>{say("save")}</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .box {
    width: 380px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 20px;
  }
  h2 {
    overflow-wrap: anywhere;
  }
  p {
    color: var(--ink-soft);
  }
  .end {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
