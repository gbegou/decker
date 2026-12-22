<!--
  The strip of the left side while layouts and themes are edited: the themes, then the
  layouts (each with its theme), by name. A click shows one on the canvas, with nothing
  of it chosen; its elements are then edited there as those of a slide.
-->
<script lang="ts">
  import type { CommandId, Registry } from "../../commands/registry";
  import type { Container } from "../../wire/Container";
  import type { OpenPresentation } from "../../slides/open.svelte";
  import { nothingIn, sameContainer } from "../../slides/selection";
  import { say } from "../../words/words";

  interface Props {
    presentation: OpenPresentation;
    /** The app's commands, for the buttons under the list; none without. */
    commands?: Registry;
    /** The commands of those buttons: a new layout, a new theme. */
    items?: CommandId[];
  }
  let { presentation, commands, items: buttons = [] }: Props = $props();

  /** Every theme and layout, as the canvas can show them, with what to call each. */
  const items = $derived.by(() => {
    const model = presentation.model;
    const themes = (model?.themes ?? []).map((theme) => ({
      container: { type: "Theme", value: theme.name } as Container,
      kind: say("design.theme"),
      of: null as string | null,
    }));
    const layouts = (model?.layouts ?? []).map((layout) => ({
      container: { type: "Layout", value: layout.name } as Container,
      kind: say("design.layout"),
      of: layout.theme,
    }));
    return [...themes, ...layouts];
  });
</script>

<section class="designs" aria-label={say("design.title")}>
  <h2>{say("design.title")}</h2>
  <ol>
    {#each items as item (`${item.container.type}:${item.container.value}`)}
      {@const shown = sameContainer(item.container, presentation.design)}
      <li>
        <button
          type="button"
          class:shown
          data-design-item="{item.container.type}:{item.container.value}"
          aria-current={shown ? "true" : undefined}
          onclick={() => presentation.select(nothingIn(item.container))}
        >
          <span class="kind">{item.kind}</span>
          <span class="name">{item.container.value}</span>
          {#if item.of}<span class="of">{say("design.of", { theme: item.of })}</span>{/if}
        </button>
      </li>
    {/each}
  </ol>
  {#if commands}
    <div class="buttons">
      {#each buttons as id (id)}
        <button type="button" class="add" data-command={id} title={commands.help(id)} onclick={() => commands.get(id).run()}>+ {commands.name(id)}</button>
      {/each}
    </div>
  {/if}
</section>

<style>
  .designs {
    display: flex;
    flex-direction: column;
    height: 100%;
    background: var(--panel);
  }
  h2 {
    margin: 0;
    padding: 10px;
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--ink-soft);
  }
  ol {
    flex: 1;
    overflow-y: auto;
    margin: 0;
    padding: 0 8px 8px;
    list-style: none;
  }
  button {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    width: 100%;
    margin-bottom: 6px;
    padding: 6px 8px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--paper);
    color: var(--paper-ink);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .buttons {
    padding: 0 8px 8px;
  }
  button.add {
    align-items: center;
    margin: 6px 0 0;
    border-style: dashed;
    background: none;
    color: var(--ink-soft);
  }
  button.add:hover {
    background: var(--hover);
  }
  button.shown {
    border-color: var(--accent);
    box-shadow: 0 0 0 1px var(--accent);
  }
  .kind,
  .of {
    font-size: 11px;
    color: var(--ink-soft);
  }
  .name {
    font-weight: 600;
  }
</style>
