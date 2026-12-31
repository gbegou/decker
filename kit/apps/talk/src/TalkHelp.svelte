<!--
  The keys of a speaker (F1): the letters and arrows decker Talk reads while presenting
  (`SPEAKER_KEYS` of ui/src/talk/keys.ts), then the shortcuts of the commands, read from the
  registry so that they can never differ from what the keys do.
-->
<script lang="ts">
  import { keepTab } from "$ui/parts/dialog";
  import type { Registry } from "$ui/commands/registry";
  import { onMac, shownKeys, shownShortcut } from "$ui/commands/shortcut";
  import LanguageField from "$ui/parts/LanguageField.svelte";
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
<div class="veil always-dark" onclick={onclose}>
  <div
    bind:this={box}
    class="dialog page"
    role="dialog"
    tabindex="-1"
    aria-label={say("talk.help.title")}
    data-talk-help
    onclick={(event) => event.stopPropagation()}
    onkeydown={(event) => {
      event.stopPropagation();
      keepTab(event.currentTarget as HTMLElement, event);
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
        <dd><kbd>{shownKeys(line.keys)}</kbd></dd>
      {/each}
      {#each shortcuts as command (command.id)}
        <dt>{say(command.id)}</dt>
        <dd><kbd>{shownShortcut(command.shortcut ?? "", onMac())}</kbd></dd>
      {/each}
    </dl>
    <p class="note">{say("talk.help.ink")}</p>
    <p class="note">{say("talk.help.oneScreen")}</p>
    <LanguageField />
    <DiagnosisRow />
  </div>
</div>

<style>
  .page {
    width: min(600px, 100%);
    max-height: 84vh;
    padding: 20px 24px;
    overflow: auto;
    outline: none;
  }
  .note {
    color: var(--ink-soft);
    margin: 4px 0;
    max-width: 70ch;
  }
  dl {
    display: grid;
    grid-template-columns: 1fr max-content;
    margin: 12px 0;
  }
  dt,
  dd {
    margin: 0;
    padding: 3px 0;
    border-bottom: 1px solid var(--line);
  }
  dd {
    padding-left: 16px;
    text-align: right;
  }
</style>
