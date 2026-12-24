<!-- The summary of an entry being written, with what it will look like under it. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { onMac } from "$ui/commands/shortcut";
  import SummaryText from "$ui/parts/library/SummaryText.svelte";
  import type { Spelled } from "$ui/wire/Spelled";
  import { say } from "$ui/words/words";

  interface Props {
    text: string;
    draw: (symbols: Spelled[]) => Promise<(string | null)[]>;
    onsave: (text: string) => void;
    oncancel: () => void;
  }
  let { text, draw, onsave, oncancel }: Props = $props();

  // The field starts with the summary there is, and is then the person's to type in.
  // svelte-ignore state_referenced_locally
  let typed = $state(text);
  /** What is shown under it: it follows after a pause, since formulas are drawn. */
  // svelte-ignore state_referenced_locally
  let shown = $state(text);
  $effect(() => {
    const now = typed;
    const timer = setTimeout(() => (shown = now), 300);
    return () => clearTimeout(timer);
  });

  /** Whether something was typed that closing the editor would lose. */
  export function changed(): boolean {
    return typed !== text;
  }

  let field: HTMLTextAreaElement | undefined = $state();
  onMount(() => field?.focus());

  const mac = onMac();
  function keyDown(event: KeyboardEvent): void {
    if (event.key === "Enter" && (mac ? event.metaKey : event.ctrlKey)) {
      event.preventDefault();
      // It is not "Cite", which these keys are in the list.
      event.stopPropagation();
      onsave(typed);
    }
  }
</script>

<div class="editor">
  <textarea bind:this={field} bind:value={typed} rows="10" aria-label={say("manager.summary")} onkeydown={keyDown}></textarea>
  <p class="hint">{say("manager.summaryHint")}</p>
  <div class="actions start">
    <button type="button" class="main" onclick={() => onsave(typed)}>{say("manager.saveSummary")}</button>
    <button type="button" onclick={oncancel}>{say("manager.cancel")}</button>
  </div>
  {#if shown.trim() !== ""}
    <div class="preview" role="region" aria-label={say("manager.preview")}><SummaryText text={shown} {draw} /></div>
  {/if}
</div>

<style>
  .editor {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }
  .preview {
    padding: var(--space-4) 10px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--surface);
  }
</style>
