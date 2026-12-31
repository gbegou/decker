<!--
  The strip of the left side while layouts and themes are edited: the themes, then the
  layouts, each with its picture; a theme shows its colors. A click shows one on the canvas, with nothing
  of it chosen; its elements are then edited there as those of a slide.
-->
<script lang="ts">
  import type { CommandId, Registry } from "../../commands/registry";
  import type { Container } from "../../wire/Container";
  import { layoutName, shownColors } from "../../slides/model";
  import type { OpenPresentation } from "../../slides/open.svelte";
  import { nothingIn, sameContainer } from "../../slides/selection";
  import { say } from "../../words/words";
  import Icon from "../../icons/Icon.svelte";
  import LayoutTile from "./LayoutTile.svelte";

  interface Props {
    presentation: OpenPresentation;
    /** The app's commands, for the buttons under the list; none without. */
    commands?: Registry;
    /** The commands of those buttons: a new layout, a new theme. */
    items?: CommandId[];
    /** Goes back to the slides. */
    onleave: () => void;
  }
  let { presentation, commands, items: buttons = [], onleave }: Props = $props();

  $effect(() => presentation.layoutPictures.look(presentation.model));

  /** Every theme and layout, as the canvas can show them, with what to call each. */
  const items = $derived.by(() => {
    const model = presentation.model;
    const several = (model?.themes.length ?? 0) > 1;
    const themes = (model?.themes ?? []).map((theme) => ({
      container: { type: "Theme", value: theme.name } as Container,
      kind: say("design.theme"),
      of: null as string | null,
      colors: shownColors(theme),
    }));
    const layouts = (model?.layouts ?? []).map((layout) => ({
      container: { type: "Layout", value: layout.name } as Container,
      kind: say("design.layout"),
      // Which theme it has is worth a line when there are several.
      of: several ? layout.theme : null,
      colors: [] as string[],
    }));
    return [...themes, ...layouts];
  });

  let list = $state<HTMLOListElement>();
  // The one on the canvas stays in view: an imported talk has a dozen layouts, and the one of the slide may be last.
  $effect(() => {
    if (presentation.design) list?.querySelector('[aria-current="true"]')?.scrollIntoView?.({ block: "nearest" });
  });
</script>

<section class="pane designs" aria-label={say("design.title")}>
  <h2 class="pane-title">{say("design.title")}</h2>
  <div class="buttons">
    <button type="button" class="add back" data-design-leave aria-keyshortcuts="Escape" onclick={onleave}><Icon name="previous" size={14} />{say("design.leave")}</button>
  </div>
  <ol bind:this={list}>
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
          {#if item.container.type === "Layout"}
            <LayoutTile name={layoutName(item.container.value)} picture={presentation.layoutPictures.address(item.container.value)} size={presentation.size} />
          {:else}
            <span class="kind">{item.kind}</span>
            <span class="name">{item.container.value}</span>
            <span class="colors" aria-hidden="true">{#each item.colors as color (color)}<span style:background={color}></span>{/each}</span>
          {/if}
          {#if item.of}<span class="of">{say("design.of", { theme: item.of })}</span>{/if}
        </button>
      </li>
    {/each}
  </ol>
  {#if commands}
    <div class="buttons">
      {#each buttons as id (id)}
        <button type="button" class="add" data-command={id} data-tip={commands.explanation(id)} onclick={() => commands.choose(id)}><Icon name="plus" size={14} />{commands.name(id)}</button>
      {/each}
    </div>
  {/if}
</section>

<style>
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
    gap: 4px;
    width: 100%;
    margin-bottom: 6px;
    padding: 6px 8px;
    border-color: var(--line);
    background-color: var(--surface);
    text-align: left;
  }
  .buttons {
    padding: 0 8px 8px;
  }
  button.add {
    flex-direction: row;
    justify-content: center;
    align-items: center;
    gap: 6px;
    margin: 6px 0 0;
    border: 1px solid var(--line-button);
    background-color: var(--button);
  }
  button.back {
    margin-top: 0;
  }
  button.shown {
    border-color: var(--accent);
    box-shadow: 0 0 0 1px var(--accent);
  }
  .kind,
  .of {
    font-size: var(--text-small);
    color: var(--ink-soft);
  }
  .name {
    font-weight: 600;
  }
  .colors {
    display: flex;
    flex-wrap: wrap;
    gap: 3px;
  }
  .colors span {
    width: 16px;
    height: 16px;
    border: 1px solid var(--line);
    border-radius: 3px;
  }
</style>
