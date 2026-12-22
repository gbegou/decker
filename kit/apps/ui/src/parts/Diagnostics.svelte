<!--
  The box of "Copy diagnostics" (Help menu): says the diagnostics are on the clipboard and
  shows them, selectable, in case the clipboard refused them. The text is made by
  `copyDiagnostics` (../backend/report.ts).
-->
<script lang="ts">
  import { say } from "../words/words";

  interface Props {
    /** The diagnostics, as put on the clipboard. */
    text: string;
    /** Called when the box closes. */
    onclose: () => void;
  }
  let { text, onclose }: Props = $props();

  let box: HTMLDivElement | undefined = $state();
  // The box takes the keyboard as soon as it shows, so that Escape closes it.
  $effect(() => box?.focus());
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="veil" onclick={onclose}>
  <div
    bind:this={box}
    class="page"
    role="dialog"
    tabindex="-1"
    aria-label={say("diagnostics.title")}
    onclick={(event) => event.stopPropagation()}
    onkeydown={(event) => {
      if (event.key === "Escape") {
        event.preventDefault();
        onclose();
      }
    }}
  >
    <h2>{say("diagnostics.title")}</h2>
    <p>{say("diagnostics.lead")}</p>
    <textarea readonly data-diagnostics value={text}></textarea>
    <div class="row"><button type="button" class="main" onclick={onclose}>OK</button></div>
  </div>
</div>

<style>
  .veil {
    position: fixed;
    inset: 0;
    z-index: 10;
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
    margin-top: 8px;
  }
</style>
