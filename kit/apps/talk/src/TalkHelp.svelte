<!--
  The keys of a speaker (F1): the letters and arrows decker Talk reads while presenting
  (`SPEAKER_KEYS` of ui/src/talk/keys.ts), then the shortcuts of the commands, read from the
  registry so that they can never differ from what the keys do.
-->
<script lang="ts">
  import type { Registry } from "$ui/commands/registry";
  import { onMac, shownShortcut } from "$ui/commands/shortcut";
  import DiagnosisRow from "$ui/parts/diagnosis/DiagnosisRow.svelte";
  import { SPEAKER_KEYS } from "$ui/talk/keys";
  import type { Words } from "$ui/words/en";
  import { say } from "$ui/words/words";

  interface Props {
    commands: Registry;
    /** Called when the page closes. */
    onclose: () => void;
  }
  let { commands, onclose }: Props = $props();

  // svelte-ignore state_referenced_locally
  const shortcuts = commands.all().filter((command) => command.shortcut && command.shortcut !== "F1");
  let box: HTMLDivElement | undefined = $state();

  // The page takes the keyboard as soon as it shows, so that Escape closes it.
  $effect(() => box?.focus());
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="veil" onclick={onclose}>
  <div
    bind:this={box}
    class="page"
    role="dialog"
    tabindex="-1"
    aria-label={say("talk.help.title")}
    data-talk-help
    onclick={(event) => event.stopPropagation()}
    onkeydown={(event) => {
      event.stopPropagation();
      if (event.key === "Escape" || event.key === "F1") {
        event.preventDefault();
        onclose();
      }
    }}
  >
    <h2>{say("talk.help.title")}</h2>
    <p class="note">{say("talk.help.note")}</p>
    <dl>
      {#each SPEAKER_KEYS as line (line.does)}
        <dt>{say(line.does as keyof Words)}</dt>
        <dd><kbd>{line.keys}</kbd></dd>
      {/each}
      {#each shortcuts as command (command.id)}
        <dt>{say(command.id)}</dt>
        <dd><kbd>{shownShortcut(command.shortcut ?? "", onMac())}</kbd></dd>
      {/each}
    </dl>
    <p class="note">{say("talk.help.ink")}</p>
    <p class="note">{say("talk.help.oneScreen")}</p>
    <DiagnosisRow />
  </div>
</div>

<style>
  .veil {
    position: fixed;
    inset: 0;
    background: rgb(0 0 0 / 0.45);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 20;
  }
  .page {
    background: var(--paper);
    color: var(--ink);
    border-radius: var(--radius);
    padding: 18px 24px;
    max-height: 90vh;
    overflow: auto;
    min-width: min(560px, 90vw);
    outline: none;
  }
  h2 {
    margin: 0 0 6px;
    font-size: 16px;
  }
  .note {
    color: var(--ink-soft);
    margin: 4px 0;
    max-width: 70ch;
  }
  dl {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 4px 24px;
    margin: 12px 0;
  }
  dt,
  dd {
    margin: 0;
  }
  dd {
    text-align: right;
  }
</style>
