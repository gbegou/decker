<!--
  The box of the diagnosis, over the window: the diagnostics, which are on the clipboard and
  shown here to be read, or copied by hand when the clipboard refused; or, when a recording has
  ended, where to save it and whether the pictures go in (they show the document, so that is
  asked in plain words).
-->
<script lang="ts">
  import type { Box, Diagnosis } from "../../diagnosis/diagnosis.svelte";
  import { say } from "../../words/words";

  interface Props {
    diagnosis: Diagnosis;
    box: Box;
  }
  let { diagnosis, box }: Props = $props();

  let page: HTMLDivElement | undefined = $state();
  // The box takes the keyboard as soon as it shows, so that Escape closes it, and gives it back
  // to what had it: the field of the pages, where the person was typing.
  $effect(() => {
    const before = document.activeElement;
    page?.focus();
    return () => {
      if (before instanceof HTMLElement && before.isConnected) before.focus();
    };
  });

  const title = $derived(say(box.type === "Text" ? "diagnosis.title" : "diagnosis.recordedTitle"));

  function close(): void {
    diagnosis.box = null;
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="veil" onclick={() => box.type === "Text" && close()}>
  <div
    bind:this={page}
    class="page"
    role="dialog"
    tabindex="-1"
    aria-label={title}
    onclick={(event) => event.stopPropagation()}
    onkeydown={(event) => {
      // The keys are the box's while it is open: the app's shortcuts do not hear them.
      event.stopPropagation();
      if (event.key === "Escape") {
        event.preventDefault();
        close();
      }
    }}
  >
    <h2>{title}</h2>
    {#if box.type === "Text"}
      <p>{say(box.copied ? "diagnosis.lead" : "diagnosis.notCopied")}</p>
      <textarea readonly data-diagnostics value={box.text}></textarea>
      <div class="row">
        <button type="button" disabled={diagnosis.busy} onclick={() => void diagnosis.save()}>{say("saveDiagnostics")}</button>
        <button type="button" class="main" onclick={close}>OK</button>
      </div>
    {:else}
      <p>{say("diagnosis.recordedLead")}</p>
      {#if box.pictures > 0}<p>{say("diagnosis.recordedPictures", { count: box.pictures })}</p>{/if}
      <div class="row">
        <button type="button" onclick={close}>{say("diagnosis.discard")}</button>
        {#if box.pictures > 0}
          <button type="button" disabled={diagnosis.busy} onclick={() => void diagnosis.save(true)}>{say("diagnosis.withPictures")}</button>
          <button type="button" class="main" disabled={diagnosis.busy} onclick={() => void diagnosis.save()}>{say("diagnosis.withoutPictures")}</button>
        {:else}
          <button type="button" class="main" disabled={diagnosis.busy} onclick={() => void diagnosis.save()}>{say("diagnosis.saveRecording")}</button>
        {/if}
      </div>
    {/if}
  </div>
</div>

<style>
  .veil {
    position: fixed;
    inset: 0;
    z-index: 40;
    display: flex;
    justify-content: center;
    align-items: flex-start;
    padding: 8vh 16px;
    background: rgba(0, 0, 0, 0.15);
  }
  .page {
    width: min(760px, 100%);
    box-sizing: border-box;
    padding: 16px 20px;
    background: var(--panel);
    color: var(--ink);
    border: 1px solid var(--line);
    border-radius: 10px;
    box-shadow: 0 12px 40px rgba(0, 0, 0, 0.25);
    outline: none;
  }
  h2 {
    margin: 0 0 6px;
  }
  textarea {
    width: 100%;
    height: 40vh;
    box-sizing: border-box;
    font-family: ui-monospace, "SF Mono", Menlo, Consolas, monospace;
    font-size: 12px;
    resize: vertical;
  }
  .row {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 8px;
  }
  button {
    padding: 5px 12px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--panel);
    cursor: pointer;
  }
  button.main {
    border-color: var(--accent);
    background: var(--accent);
    color: var(--paper);
  }
</style>
