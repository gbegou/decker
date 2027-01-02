<!--
  The panel of a layout or a theme being edited, when none of its elements is
  selected: its name, the theme a layout belongs to, the fonts and colors of its text and
  its background. A change sends the
  fields that differ (`changeFields`); its elements are changed on the canvas, as those of
  a slide.
-->
<script lang="ts">
  import { keptFields } from "../../document/kept.svelte";
  import type { Container } from "../../wire/Container";
  import type { SlideLayout } from "../../wire/SlideLayout";
  import type { SlideCommand } from "../../wire/SlideCommand";
  import type { Size } from "../../wire/Size";
  import type { Theme } from "../../wire/Theme";
  import { changeFields } from "../../slides/changes";
  import { HIDES_THEME, LAYOUT_STYLE, THEME } from "../../slides/fields";
  import { layoutName } from "../../slides/model";
  import { say } from "../../words/words";
  import Fields from "../inspect/Fields.svelte";
  import Placeholders from "./Placeholders.svelte";
  import Variables from "./Variables.svelte";

  interface Props {
    /** Which one: a layout or a theme, by name. */
    container: Container;
    /** The layout or the theme, as the presentation has it. */
    design: SlideLayout | Theme;
    /** The themes a layout can belong to. */
    themes: Theme[];
    /** The size of the slides. */
    size: Size;
    /** Runs a command. */
    run: (command: SlideCommand) => void;
  }
  let { container, design, themes, size, run }: Props = $props();
  const kept = keptFields();

  /** Sends what changed in the layout or the theme. */
  function changed(after: SlideLayout | Theme): void {
    const command = changeFields({ type: container.type === "Layout" ? "Layout" : "Theme", value: design.name }, design, after);
    if (command) run(command);
  }

  /** The layout edited; `null` while a theme is. */
  const layout = $derived(container.type === "Layout" ? (design as SlideLayout) : null);

  /** The theme the layout takes from; `null` for a theme, or a layout of its own. */
  const theme = $derived(themes.find((one) => one.name === layout?.theme) ?? null);

  /** Gives it another name; the slides and layouts that use it follow. */
  function rename(typed: string, old: string, field: { value: string }): boolean {
    const name = typed.trim();
    if (name === "" || name === old) field.value = old;
    else run({ type: container.type === "Layout" ? "RenameLayout" : "RenameTheme", value: { old, new: name } });
    return false;
  }
</script>

<div class="panel" data-design-panel={design.name}>
  <label>
    <span>{container.type === "Layout" ? say("design.layout") : say("design.theme")}</span>
    <input data-design-name {@attach kept(() => design.name, rename, { of: () => design.name })} />
  </label>
  {#if layout}
    <label>
      <span>{say("design.itsTheme")}</span>
      <select data-design-theme value={layout.theme ?? ""} onchange={(event) => changed({ ...layout, theme: event.currentTarget.value || null })}>
        <option value="">{say("design.noTheme")}</option>
        {#each themes as { name } (name)}<option value={name}>{name}</option>{/each}
      </select>
    </label>
  {/if}
  <p class="hint">{say("design.shown", { name: layout ? layoutName(design.name) : design.name })}</p>
  <Fields of={design} groups={layout ? [...LAYOUT_STYLE, ...(layout.theme ? [HIDES_THEME] : [])] : THEME} fallback={theme} onchange={changed} />
  <Placeholders {design} {theme} {size} onchange={changed} />
  <Variables {run} />
</div>

<style>
  .panel {
    /* Not a flex column, for its fieldsets: see controls.css. */
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 12px;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  label > span {
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .hint {
    color: var(--ink-soft);
  }
</style>
