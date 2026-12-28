<!--
  The box of the diagnosis, over the window: the diagnostics, which are on the clipboard and
  shown here to be read, or copied by hand when the clipboard refused; or, when a recording has
  ended, where to save it and whether the pictures go in (they show the document, so that is
  asked in plain words).
-->
<script lang="ts">
  import { keepTab } from "../dialog";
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
    class="dialog page"
    role="dialog"
    tabindex="-1"
    aria-label={title}
    onclick={(event) => event.stopPropagation()}
    onkeydown={(event) => {
      // The keys are the box's while it is open: the app's shortcuts do not hear them.
      event.stopPropagation();
      keepTab(event.currentTarget as HTMLElement, event);
      if (event.key === "Escape") {
        event.preventDefault();
        close();
      }
    }}
  >
    <h2>{title}</h2>
    {#if box.type === "Text"}
      <p>{say(box.copied ? "diagnosis.lead" : "diagnosis.notCopied")}</p>
      <textarea readonly aria-label={say("diagnosis.title")} data-diagnostics value={box.text}></textarea>
      <div class="actions">
        <button type="button" disabled={diagnosis.busy} onclick={() => void diagnosis.save()}>{say("saveDiagnostics")}</button>
        <button type="button" class="main" onclick={close}>{say("news.close")}</button>
      </div>
    {:else}
      <p>{say("diagnosis.recordedLead")}</p>
      {#if box.pictures > 0}<p>{say("diagnosis.recordedPictures", { count: box.pictures })}</p>{/if}
      <div class="actions">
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
    z-index: 40;
  }
  .page {
    width: min(780px, 100%);
    padding: 20px 24px;
    outline: none;
  }
  h2 {
    margin: 0 0 6px;
  }
  textarea {
    width: 100%;
    height: 40vh;
    margin-top: 10px;
    font-family: var(--mono);
    font-size: var(--text-small);
  }
  .actions {
    margin-top: 14px;
  }
</style>
