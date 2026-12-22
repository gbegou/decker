<!--
  The page of keys (F1): every shortcut of the window, by menu, read from the command
  registry so that it can never differ from what the keys do.
-->
<script lang="ts">
  import { keyGroups } from "../commands/help";
  import type { Registry } from "../commands/registry";
  import { onMac } from "../commands/shortcut";
  import { say } from "../words/words";
  import DiagnosisRow from "./diagnosis/DiagnosisRow.svelte";
  import type { Menu } from "./Menus.svelte";

  interface Props {
    commands: Registry;
    menus: Menu[];
    /** Called when the page closes. */
    onclose: () => void;
  }
  let { commands, menus, onclose }: Props = $props();

  // svelte-ignore state_referenced_locally
  const groups = keyGroups(commands, menus, onMac(), "help.other");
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
    aria-label={say("help.title")}
    onclick={(event) => event.stopPropagation()}
    onkeydown={(event) => {
      if (event.key === "Escape" || event.key === "F1") {
        event.preventDefault();
        onclose();
      }
    }}
  >
    <h2>{say("help.title")}</h2>
    <p class="note">{say("help.note")}</p>
    <p class="note">{say("help.contextMenu")}</p>
    <div class="groups">
      {#each groups as group (group.title)}
        <section>
          <h3>{say(group.title)}</h3>
          <dl>
            {#each group.lines as line (line.id)}
              <dt>{line.name}</dt>
              <dd><kbd>{line.keys}</kbd></dd>
            {/each}
          </dl>
        </section>
      {/each}
    </div>
    <DiagnosisRow />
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
    max-height: 80vh;
    overflow: auto;
    box-sizing: border-box;
    padding: 16px 20px;
    background: var(--panel);
    color: var(--ink);
    border: 1px solid var(--line);
    border-radius: 10px;
    box-shadow: 0 12px 40px rgba(0, 0, 0, 0.25);
    outline: none;
  }
  h2,
  h3 {
    margin: 0 0 6px;
  }
  h3 {
    font-size: 11px;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--ink-soft);
  }
  .note {
    margin: 0 0 12px;
    color: var(--ink-soft);
  }
  .groups {
    columns: 2 280px;
    column-gap: 24px;
  }
  section {
    break-inside: avoid;
    margin-bottom: 14px;
  }
  dl {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 3px 12px;
    margin: 0;
  }
  dt,
  dd {
    margin: 0;
  }
  kbd {
    font-family: ui-monospace, "SF Mono", Menlo, Consolas, monospace;
    font-size: 12px;
    color: var(--ink-soft);
  }
</style>
