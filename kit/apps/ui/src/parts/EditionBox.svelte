<!--
  The question asked before an export to another format than PDF, of a document with editions: which one? Escape, and a
  click beside the box, export nothing.
-->
<script lang="ts">
  import { tick } from "svelte";
  import type { FileWork } from "../session/fileWork.svelte";
  import { say } from "../words/words";
  import { dialog } from "./dialog";
  import EditionField from "./EditionField.svelte";

  interface Props {
    work: FileWork;
    /** Whether the file is a presentation. */
    slides?: boolean;
  }
  let { work, slides = false }: Props = $props();

  let form: HTMLFormElement | undefined = $state();
  let chosen: string | null = $state(null);
  $effect(() => {
    if (!work.edition) return;
    chosen = null;
    void tick().then(() => form?.querySelector("select")?.focus());
  });
</script>

{#if work.edition}
  {@const { editions, answer } = work.edition}
  <div class="veil" role="presentation" onclick={(event) => event.target === event.currentTarget && answer(undefined)}>
    <div class="dialog box" role="dialog" tabindex="-1" aria-labelledby="edition-question" data-edition-box use:dialog={() => answer(undefined)}>
      <h2 id="edition-question">{say("edition.edition")}</h2>
      <p>{say(!slides ? "edition.exportHint" : editions[0]?.id === "" ? "edition.exportSlidesHint" : "edition.exportPowerPointHint")}</p>
      <form
        bind:this={form}
        onsubmit={(event) => {
          event.preventDefault();
          answer(chosen);
        }}
      >
        <EditionField {editions} {slides} bind:chosen />
        <div class="end">
          <button type="button" onclick={() => answer(undefined)}>{say("settings.cancel")}</button>
          <button type="submit" class="main">{say("edition.export")}</button>
        </div>
      </form>
    </div>
  </div>
{/if}

<style>
  .box {
    width: 440px;
    padding: 20px;
  }
  .box,
  form {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  p {
    margin: 0;
    color: var(--ink-soft);
  }
  .end {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
