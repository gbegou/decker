<!--
  The page of keys (F1): every shortcut of the window, by menu, read from the command
  registry so that it can never differ from what the keys do.
-->
<script lang="ts">
  import { keepTab } from "./dialog";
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
    class="dialog page"
    role="dialog"
    tabindex="-1"
    aria-label={say("help.title")}
    onclick={(event) => event.stopPropagation()}
    onkeydown={(event) => {
      keepTab(event.currentTarget as HTMLElement, event);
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
  .page {
    display: flex;
    flex-direction: column;
    width: min(780px, 100%);
    max-height: 80vh;
    padding: 20px 24px;
    overflow: auto;
    outline: none;
  }
  .note {
    margin: 0 0 6px;
    max-width: 80ch;
    color: var(--ink-soft);
  }
  .groups {
    columns: 2 300px;
    column-gap: 40px;
    margin: 12px 0 8px;
  }
  section {
    break-inside: avoid;
    margin-bottom: 14px;
  }
  dl {
    display: grid;
    grid-template-columns: 1fr max-content;
    margin: 0;
  }
  dt,
  dd {
    margin: 0;
    padding: 3px 0;
    border-bottom: 1px solid var(--line);
  }
  h2 {
    margin-bottom: 6px;
  }
  h3 {
    margin: 0 0 6px;
  }
  dd {
    padding-left: 16px;
    text-align: right;
  }
</style>
